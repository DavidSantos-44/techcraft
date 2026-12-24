//! Base de colocação do livro de receitas. Usa o mesmo contrato de
//! ingredientes da grade tradicional; não cria pilhas do nada.
use super::{CraftingGrid, Recipe, ingredient_matches};
use crate::item::{Inventory, ItemId, ItemRegistry, ItemStack};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceError { NotInGrid, GridOccupied, MissingMaterials, InventoryFull }

/// Materialização em uma grade vazia, um item por célula. A interface
/// pode usar o mesmo plano para indicar se a receita está disponível.
/// Não sobrescreve a grade, nem consome pilhas especiais por engano.
pub fn placement(
    recipe: &Recipe, width: usize, height: usize, inventory: &Inventory, registry:&ItemRegistry,
) -> Result<Vec<Option<ItemId>>, PlaceError> {
    placement_amount(recipe,width,height,inventory,1,registry)
}

// O livro pode consumir uma ferramenta nova, não uma usada, nomeada,
// encantada ou com conteúdo próprio. Comparar com a pilha de fábrica
// preserva todos os componentes e não altera as regras do comércio.
// Referência: RecipeMatcher.addUnenchantedInput, Java 1.21.1.
fn eligible(s:ItemStack,registry:&ItemRegistry)->bool{
    registry.get(s.item).is_some()&&s.count>0&&s.count<=registry.max_stack(s.item)
        &&ItemStack{count:1,..s}==ItemStack::new(registry,s.item,1)
}
fn count_eligible(inv:&Inventory,id:ItemId,registry:&ItemRegistry)->u32{
    inv.slots.iter().flatten().filter(|s|s.item==id&&eligible(**s,registry)).map(|s|u32::from(s.count)).sum()
}
fn remove_eligible(inv:&mut Inventory,id:ItemId,count:u32,registry:&ItemRegistry)->bool{
    if count_eligible(inv,id,registry)<count{return false;}
    let mut left=count;
    for slot in &mut inv.slots{
        if left==0{break;}
        if let Some(s)=slot.as_mut(){
            if s.item==id&&eligible(*s,registry){
                let n=left.min(u32::from(s.count));left-=n;s.count-=n as u8;
                if s.count==0{*slot=None;}
            }
        }
    }
    left==0
}
fn placement_amount(
    recipe: &Recipe, width: usize, height: usize, inventory: &Inventory,
    amount: u8, registry: &ItemRegistry,
) -> Result<Vec<Option<ItemId>>, PlaceError> {
    if !matches!((width,height), (2,2)|(3,3)) { return Err(PlaceError::NotInGrid); }
    let mut required = vec![None; width*height];
    if recipe.is_shapeless() {
        if recipe.ingredients.is_empty() || recipe.ingredients.len()>required.len() {
            return Err(PlaceError::NotInGrid);
        }
        for (cell, &id) in required.iter_mut().zip(&recipe.ingredients) { *cell=Some(id); }
    } else {
        if recipe.width == 0 || recipe.height == 0 || recipe.width>width || recipe.height>height
            || recipe.pattern.len()!=recipe.width*recipe.height
        { return Err(PlaceError::NotInGrid); }
        for y in 0..recipe.height {
            required[y*width..y*width+recipe.width]
                .copy_from_slice(&recipe.pattern[y*recipe.width..(y+1)*recipe.width]);
        }
    }
    let mut items: Vec<_> = inventory.slots.iter().flatten().map(|s| s.item).collect();
    items.sort_unstable();
    items.dedup();
    // Cada célula recebe uma única variante. A quantidade cabe naquela
    // pilha, inclusive para ingredientes com limite menor que 64.
    let mut amounts: Vec<_> = items.iter().map(|id| {
        if registry.max_stack(*id)<amount { 0 }
        else { count_eligible(inventory,*id,registry)/u32::from(amount) }
    }).collect();
    let mut matches = required.iter().enumerate().filter_map(|(cell,&wanted)| {
        let wanted = wanted?;
        let possible: Vec<_> = items.iter().enumerate().filter_map(|(i,&actual)| {
            (amounts[i]>0 && (if recipe.is_shapeless() { crate::item::canonical_item_id(wanted)==crate::item::canonical_item_id(actual) }
                else { ingredient_matches(recipe,Some(wanted),Some(actual)) })).then_some(i)
        }).collect();
        Some((cell,possible))
    }).collect::<Vec<_>>();
    if matches.is_empty() { return Err(PlaceError::NotInGrid); }
    matches.sort_by_key(|(_,possible)| possible.len());
    let mut result = vec![None; width*height];
    fn assign(matches: &[(usize,Vec<usize>)], items: &[ItemId], amounts: &mut [u32],
        result: &mut [Option<ItemId>]) -> bool
    {
        let Some(((cell,possible),rest)) = matches.split_first() else { return true; };
        for &i in possible {
            if amounts[i]==0 { continue; }
            amounts[i]-=1;
            result[*cell]=Some(items[i]);
            if assign(rest,items,amounts,result) { return true; }
            amounts[i]+=1;
        }
        result[*cell]=None;
        false
    }
    if assign(&matches,&items,&mut amounts,&mut result) { Ok(result) }
    else { Err(PlaceError::MissingMaterials) }
}

pub fn place_once(
    recipe: &Recipe, grid: &mut CraftingGrid, inventory: &mut Inventory, registry: &ItemRegistry,
) -> Result<(), PlaceError> {
    if grid.cells.len()!=grid.width.saturating_mul(grid.height) { return Err(PlaceError::NotInGrid); }
    if grid.cells.iter().any(Option::is_some) { return Err(PlaceError::GridOccupied); }
    let plan = placement(recipe,grid.width,grid.height,inventory,registry)?;
    // Stage inventory: either all ingredients are placed, or neither side changes.
    let mut staged = inventory.clone();
    for id in plan.iter().copied().flatten() {
        if !remove_eligible(&mut staged,id,1,registry) { return Err(PlaceError::MissingMaterials); }
    }
    for (slot,id) in grid.cells.iter_mut().zip(plan) {
        *slot = id.map(|id| ItemStack::new(registry,id,1));
    }
    *inventory=staged;
    Ok(())
}


/// Troca de receita: recolhe a grade para o inventário de forma
/// transacional. Se qualquer pilha não couber ou faltar ingrediente,
/// preserva inventário, grade e metadados, sem jogar itens no chão.
pub fn replace_once(
    recipe: &Recipe, grid: &mut CraftingGrid, inventory: &mut Inventory, registry: &ItemRegistry,
) -> Result<(), PlaceError> {
    if !matches!((grid.width,grid.height),(2,2)|(3,3))
        || grid.cells.len()!=grid.width*grid.height
    { return Err(PlaceError::NotInGrid); }

    let mut staged = inventory.clone();
    for stack in grid.cells.iter().copied().flatten() {
        if staged.add(stack,registry).is_some() { return Err(PlaceError::InventoryFull); }
    }
    let mut replacement = CraftingGrid::new(grid.width,grid.height);
    place_once(recipe,&mut replacement,&mut staged,registry)?;
    *grid = replacement;
    *inventory = staged;
    Ok(())
}

/// Mantém a lista estável enquanto o jogador só move o mouse.
/// A atualização da lista não mexe no mundo nem nas pilhas reais.
pub struct BookSession {
    pub open: bool,
    pub page: usize,
    key: Option<(Inventory,CraftingGrid)>,
    pub available: Vec<usize>,
    pub craftable: std::collections::HashSet<usize>,
    pub only_craftable: bool,
    pub search: String,
    pub search_focused: bool,
    pub category: Option<crate::vanilla_data::RecipeBookCategory>,
}

impl Default for BookSession {
    fn default() -> Self { Self { open:false,page:0,key:None,available:Vec::new(),
        craftable:std::collections::HashSet::new(),only_craftable:true,
        search:String::new(),search_focused:false,category:None } }
}

impl BookSession {
    pub fn invalidate(&mut self) { self.key=None; }

    pub fn edit_search(&mut self, text:Option<&str>) {
        if let Some(text)=text {
            let remaining=32usize.saturating_sub(self.search.chars().count());
            self.search.extend(text.chars().filter(|c|c.is_alphanumeric() || *c==' ' || *c=='-')
                .take(remaining));
        } else {
            self.search.pop();
        }
        self.page=0;
        self.invalidate();
    }

    pub fn refresh(&mut self, recipes:&[Recipe], inventory:&Inventory, grid:&CraftingGrid,
        registry:&ItemRegistry, allowed:Option<&[bool]>)
    {
        let data=if self.search.is_empty() && self.category.is_none() { None }
            else { crate::vanilla_data::global() };
        self.refresh_with_data(recipes,inventory,grid,registry,allowed,data);
    }

    pub fn refresh_with_data(&mut self, recipes:&[Recipe], inventory:&Inventory, grid:&CraftingGrid,
        registry:&ItemRegistry, allowed:Option<&[bool]>,data:Option<&crate::vanilla_data::VanillaData>,
    ) {
        if self.key.as_ref().is_some_and(|(old_inv,old_grid)| old_inv==inventory && old_grid==grid) {
            return;
        }
        self.key=Some((inventory.clone(),grid.clone()));
        self.available.clear();
        self.craftable.clear();
        let mut combined=inventory.clone();
        let can_clear=grid.cells.iter().copied().flatten().all(|stack|combined.add(stack,registry).is_none());
        let query=crate::hud::normalize_search(self.search.trim());
        let mut wool_groups=[None::<usize>;16];
        let mut dark_oak_recipe: Option<usize> = None;
        for (i,recipe) in recipes.iter().enumerate() {
            let fits=if recipe.is_shapeless() { recipe.ingredients.len()<=grid.cells.len() }
                else { recipe.width<=grid.width && recipe.height<=grid.height };
            if !fits || !allowed.and_then(|rules|rules.get(i)).copied().unwrap_or(true) { continue; }
            if self.category.is_some() && data.and_then(|data|data.local_recipe_category(recipe))!=self.category {
                continue;
            }
            if !query.is_empty() {
                let display=registry.get(recipe.output).map(|def| {
                    if let Some(data)=data { data.display_name_or(def.name) }
                    else { crate::vanilla_data::own_display_name(def.name).unwrap_or(def.name) }
                }).unwrap_or(recipe.name);
                if !crate::hud::normalize_search(display).contains(&query)
                    && !crate::hud::normalize_search(recipe.name).contains(&query) { continue; }
            }
            let ready=can_clear && placement(recipe,grid.width,grid.height,&combined,registry).is_ok();
            if ready { self.craftable.insert(i); }
            if ready || !self.only_craftable {
                // Recolorações compartilham uma entrada de livro por
                // cor de destino; se houver uma variante fabricável
                // ela representa o grupo. As receitas individuais
                // continuam disponíveis na grade e na descoberta.
                let group=crate::dye_palette::DyeColor::from_wool(recipe.output).filter(|c|
                    recipe.is_shapeless() && recipe.ingredients.len()==2 &&
                    recipe.ingredients.contains(&c.dye()) &&
                    recipe.ingredients.iter().any(|&v|crate::dye_palette::DyeColor::from_wool(v).is_some()));
                if let Some(color)=group {
                    let slot=&mut wool_groups[color as usize];
                    if let Some(at)=*slot {
                        if ready && !self.craftable.contains(&self.available[at]) {self.available[at]=i;}
                    } else { *slot=Some(self.available.len());self.available.push(i); }
                } else if recipe.output == crate::item::ITEM_DARK_OAK_PLANKS
                    && recipe.is_shapeless() && recipe.ingredients == [crate::item::ITEM_DARK_OAK_LOG]
                    && recipe.output_count == 4 {
                    // Dois registros legados idênticos: um botão no livro,
                    // sem renumerar os índices de descoberta já persistidos.
                    if let Some(at)=dark_oak_recipe {
                        if ready && !self.craftable.contains(&self.available[at]) {self.available[at]=i;}
                    } else {dark_oak_recipe=Some(self.available.len());self.available.push(i);}
                } else {self.available.push(i);}
            }
        }
    }
}

/// Enche uma grade para o maior número de fabricações disponível.
/// Não mistura espécies na mesma pilha e não consome nada se falhar.
pub fn replace_max(
    recipe:&Recipe, grid:&mut CraftingGrid, inventory:&mut Inventory, registry:&ItemRegistry,
) -> Result<u8, PlaceError> {
    if !matches!((grid.width,grid.height),(2,2)|(3,3))
        || grid.cells.len()!=grid.width*grid.height
    { return Err(PlaceError::NotInGrid); }
    let mut staged=inventory.clone();
    for stack in grid.cells.iter().copied().flatten() {
        if staged.add(stack,registry).is_some() { return Err(PlaceError::InventoryFull); }
    }
    // Valida formato e viabilidade sem modificar estado. Acima do
    // máximo de uma quantidade viável também é inviável.
    let mut best=placement_amount(recipe,grid.width,grid.height,&staged,1,registry)?;
    let (mut low,mut high)=(1,65);
    while high-low>1 {
        let mid=(high+low)/2;
        match placement_amount(recipe,grid.width,grid.height,&staged,mid,registry) {
            Ok(plan)=>{ best=plan; low=mid; }
            Err(PlaceError::MissingMaterials)=>high=mid,
            Err(error)=>return Err(error),
        }
    }
    for id in best.iter().copied().flatten() {
        if !remove_eligible(&mut staged,id,u32::from(low),registry) { return Err(PlaceError::MissingMaterials); }
    }
    for (cell,id) in grid.cells.iter_mut().zip(best) {
        *cell=id.map(|id|ItemStack::new(registry,id,low));
    }
    *inventory=staged;
    Ok(low)
}
