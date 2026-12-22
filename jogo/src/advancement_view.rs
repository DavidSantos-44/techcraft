//! Árvore de avanços construída a partir do catálogo lido localmente.
//! Visibilidade conferida no Java 1.21.1: AdvancementVisibilityEvaluator
//! (cliente oficial 30c73b1c5da787909b2f73340419fdf13b9def88).
//! Layout de árvore arrumada por Walker/Buchheim (DOI 10.1007/3-540-36151-0_32).
//! Ainda não é a tela visual: ordem estável por chave, não afirmamos
//! reproduzir a iteração do mapa Java. Nenhum recurso gráfico embutido.
use crate::advancement::{Catalog,Progress};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Status{Show,Hide,Unchanged}

#[derive(Clone,Copy,Debug,PartialEq)]
pub struct NodePosition{
    pub advancement:usize,
    pub parent:Option<usize>, // índice do avanço visível mais próximo na árvore completa
    pub root:usize,
    pub column:u16,pub row:f32,
}

pub struct Forest{
    parents:Vec<Option<usize>>,
    children:Vec<Vec<usize>>,
    roots:Vec<usize>,
    // Inclui posições ocultas: revelar um avanço nunca rearranja a árvore.
    pub positions:Vec<NodePosition>,
}
impl Forest{
    pub fn new(catalog:&Catalog)->Self{
        let count=catalog.entries.len();
        let mut parents=vec![None;count];let mut children=vec![Vec::new();count];let mut roots=Vec::new();
        for (i,a) in catalog.entries.iter().enumerate(){
            if let Some(parent)=&a.parent{
                if let Ok(j)=catalog.entries.binary_search_by(|x|x.id.cmp(parent)){
                    parents[i]=Some(j);children[j].push(i);
                }
                // Parent ausente não transforma filho em uma aba raiz.
            }else{roots.push(i);}
        }
        let mut positions=Vec::new();
        for &root in &roots{
            if !catalog.entries[root].has_display{continue;}
            let mut nodes=Vec::new();
            add_display_nodes(catalog,&children,root,None,&mut nodes);
            if nodes.is_empty(){continue;}
            walk_first(&mut nodes,0);
            let mut min=f32::INFINITY;
            walk_second(&mut nodes,0,0.,0,&mut min);
            let offset=-min.min(0.);
            positions.extend(nodes.iter().map(|n|NodePosition{advancement:n.advancement,
                parent:n.parent.map(|p|nodes[p].advancement),root,column:n.column,row:n.row+offset}));
        }
        Self{parents,children,roots,positions}
    }
    /// Java avalia o nó e até dois ancestrais, primeiro SHOW/HIDE vence.
    /// Nó já obtido ou descendente revelado também mantém ancestrais.
    pub fn visibility(&self,catalog:&Catalog,progress:&Progress)->Vec<bool>{
        if catalog.entries.len()!=self.parents.len(){return vec![false;catalog.entries.len()];}
        let done:Vec<_>=catalog.entries.iter().map(|a|progress.completed(a)).collect();
        let rules:Vec<_>=catalog.entries.iter().zip(&done).map(|(a,&done)|{
            if !a.has_display{Status::Hide}else if done{Status::Show}
            else if a.hidden{Status::Hide}else{Status::Unchanged}
        }).collect();
        let mut visible=vec![false;done.len()];
        let mut order=Vec::with_capacity(done.len());let mut todo=self.roots.clone();
        while let Some(i)=todo.pop(){
            order.push(i);todo.extend(self.children[i].iter().copied());
            let mut here=Some(i);let mut near=false;
            for _ in 0..3{
                let Some(j)=here else{break;};
                match rules[j]{Status::Show=>{near=true;break;},Status::Hide=>break,Status::Unchanged=>{}}
                here=self.parents[j];
            }
            visible[i]=done[i]||near;
        }
        for i in order.into_iter().rev(){
            if visible[i]{if let Some(p)=self.parents[i]{visible[p]=true;}}
        }
        visible
    }
    pub fn visible_tabs(&self,visible:&[bool])->Vec<usize>{
        self.positions.iter().filter(|n|n.parent.is_none()&&visible.get(n.advancement)==Some(&true))
            .map(|n|n.advancement).collect()
    }
}

#[derive(Debug)]
struct Layout{
    advancement:usize,parent:Option<usize>,children:Vec<usize>,number:usize,
    ancestor:usize,thread:Option<usize>,
    prelim:f32,modifier:f32,change:f32,shift:f32,column:u16,row:f32,
}
fn add_display_nodes(c:&Catalog,children:&[Vec<usize>],id:usize,parent:Option<usize>,nodes:&mut Vec<Layout>){
    let current=if c.entries[id].has_display{
        let i=nodes.len();let number=parent.map_or(0,|p|nodes[p].children.len());
        nodes.push(Layout{advancement:id,parent,children:Vec::new(),number,ancestor:i,thread:None,
            prelim:0.,modifier:0.,change:0.,shift:0.,column:0,row:0.});
        if let Some(p)=parent{nodes[p].children.push(i);}
        Some(i)
    }else{parent}; // nó sem display não ocupa espaço nem gera widget
    for &j in &children[id]{add_display_nodes(c,children,j,current,nodes);}
}
fn previous(nodes:&[Layout],v:usize)->Option<usize>{
    let p=nodes[v].parent?;nodes[v].number.checked_sub(1).map(|i|nodes[p].children[i])
}
fn left(nodes:&[Layout],v:usize)->Option<usize>{nodes[v].children.first().copied().or(nodes[v].thread)}
fn right(nodes:&[Layout],v:usize)->Option<usize>{nodes[v].children.last().copied().or(nodes[v].thread)}
fn move_subtree(nodes:&mut[Layout],a:usize,b:usize,amount:f32){
    let distance=nodes[b].number-nodes[a].number;
    let share=amount/distance as f32;
    nodes[b].change-=share;nodes[b].shift+=amount;nodes[a].change+=share;
    nodes[b].prelim+=amount;nodes[b].modifier+=amount;
}
fn apportion(nodes:&mut[Layout],v:usize,mut default_ancestor:usize)->usize{
    let Some(prev)=previous(nodes,v)else{return default_ancestor;};
    let mut inner_left=prev;let mut inner_right=v;
    let mut outer_left=nodes[nodes[v].parent.unwrap()].children[0];let mut outer_right=v;
    let (mut il,mut ir,mut ol,mut or)=(nodes[inner_left].modifier,nodes[inner_right].modifier,
        nodes[outer_left].modifier,nodes[outer_right].modifier);
    while let (Some(l),Some(r))=(right(nodes,inner_left),left(nodes,inner_right)){
        inner_left=l;inner_right=r;
        // Contornos exteriores permanecem definidos quando os dois
        // interiores coexistem, pelos links criados na caminhada.
        outer_left=left(nodes,outer_left).expect("contorno esquerdo");
        outer_right=right(nodes,outer_right).expect("contorno direito");
        nodes[outer_right].ancestor=v;
        let amount=nodes[inner_left].prelim+il-(nodes[inner_right].prelim+ir)+1.;
        if amount>0.{
            let a=nodes[inner_left].ancestor;
            let ancestor=if nodes[a].parent==nodes[v].parent{a}else{default_ancestor};
            move_subtree(nodes,ancestor,v,amount);
            ir+=amount;or+=amount;
        }
        il+=nodes[inner_left].modifier;ir+=nodes[inner_right].modifier;
        ol+=nodes[outer_left].modifier;or+=nodes[outer_right].modifier;
    }
    if let Some(thread)=right(nodes,inner_left).filter(|_|right(nodes,outer_right).is_none()){
        nodes[outer_right].thread=Some(thread);nodes[outer_right].modifier+=il-or;
    }else{
        if let Some(thread)=left(nodes,inner_right).filter(|_|left(nodes,outer_left).is_none()){
            nodes[outer_left].thread=Some(thread);nodes[outer_left].modifier+=ir-ol;
        }
        default_ancestor=v;
    }
    default_ancestor
}
fn walk_first(nodes:&mut[Layout],v:usize){
    let prev=previous(nodes,v);
    if nodes[v].children.is_empty(){
        if let Some(p)=prev{nodes[v].prelim=nodes[p].prelim+1.;}
        return;
    }
    let kids=nodes[v].children.clone();let mut ancestor=kids[0];
    for &child in &kids{
        walk_first(nodes,child);ancestor=apportion(nodes,child,ancestor);
    }
    let mut shift=0.;let mut change=0.;
    for &child in kids.iter().rev(){
        nodes[child].prelim+=shift;nodes[child].modifier+=shift;
        change+=nodes[child].change;shift+=nodes[child].shift+change;
    }
    let midpoint=(nodes[kids[0]].prelim+nodes[*kids.last().unwrap()].prelim)*0.5;
    if let Some(p)=prev{
        nodes[v].prelim=nodes[p].prelim+1.;nodes[v].modifier=nodes[v].prelim-midpoint;
    }else{nodes[v].prelim=midpoint;}
}
fn walk_second(nodes:&mut[Layout],v:usize,modifiers:f32,column:u16,min:&mut f32){
    let row=nodes[v].prelim+modifiers;nodes[v].row=row;nodes[v].column=column;
    *min=(*min).min(row);
    let next=modifiers+nodes[v].modifier;
    for i in 0..nodes[v].children.len(){
        let child=nodes[v].children[i];walk_second(nodes,child,next,column+1,min);
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::advancement::Advancement;
    use crate::vanilla_data::TagBake;
    fn node(id:&str,parent:Option<&str>,display:bool,hidden:bool)->Advancement{
        let mut json=String::from("{");
        if let Some(p)=parent{json.push_str(&format!(r#""parent":"{p}","#));}
        if display{json.push_str(&format!(r#""display":{{"title":{{"translate":"advancements.qa.{id}.title"}},"hidden":{hidden}}},"#));}
        json.push_str(r#""criteria":{"done":{"trigger":"minecraft:tick"}}}"#);
        Advancement::from_local(id,json.as_bytes(),&TagBake::default(),|_|None).unwrap()
    }
    fn mark(p:&mut Progress,id:&str){p.obtained.entry(format!("minecraft:{id}")).or_default().insert("done".into());}
    fn idx(c:&Catalog,id:&str)->usize{c.entries.iter().position(|a|a.id==format!("minecraft:{id}")).unwrap()}
    #[test]
    fn visibility_two_ancestors_hidden_and_orphan_not_tab(){
        let c=Catalog::new(vec![
            node("story/root",None,true,false),
            node("story/a",Some("minecraft:story/root"),true,false),
            node("story/b",Some("minecraft:story/a"),true,false),
            node("story/c",Some("minecraft:story/b"),true,false),
            node("story/secret",Some("minecraft:story/root"),true,true),
            node("story/secret_child",Some("minecraft:story/secret"),true,false),
            node("story/transparent",Some("minecraft:story/a"),false,false),
            node("story/after",Some("minecraft:story/transparent"),true,false),
            node("nether/root",None,true,false),
            node("story/orphan",Some("minecraft:absent"),true,false),
        ]).unwrap();
        let forest=Forest::new(&c);let mut p=Progress::default();
        let visible=forest.visibility(&c,&p);assert!(!visible.iter().any(|&v|v));
        mark(&mut p,"story/root");
        let v=forest.visibility(&c,&p);
        for id in ["story/root","story/a","story/b"]{assert!(v[idx(&c,id)],"{id}");}
        for id in ["story/c","story/secret","story/secret_child","story/after","story/orphan","nether/root"]{assert!(!v[idx(&c,id)],"{id}");}
        mark(&mut p,"story/secret_child");mark(&mut p,"story/after");mark(&mut p,"story/orphan");
        let v=forest.visibility(&c,&p);
        for id in ["story/secret","story/secret_child","story/transparent","story/after"]{assert!(v[idx(&c,id)],"{id}");}
        assert!(!v[idx(&c,"story/orphan")]);assert_eq!(forest.visible_tabs(&v),vec![idx(&c,"story/root")]);
        let after=forest.positions.iter().find(|n|n.advancement==idx(&c,"story/after")).unwrap();
        assert_eq!(after.parent,Some(idx(&c,"story/a")));assert_eq!(after.column,2);
        assert_eq!(forest.positions.len(),8);
        assert!(!forest.positions.iter().any(|n|n.advancement==idx(&c,"story/orphan")||n.advancement==idx(&c,"story/transparent")));
        println!("ADVANCEMENT_VISIBILITY_OK depth=2 hidden=1 descendant=1 orphan=1 transparent=1 tabs=1");
    }
    #[test]
    fn requirements_count_or_alternatives_once_and_local_background_safe(){
        let json=br#"{"display":{"title":{"translate":"advancements.qa.title"},"background":"minecraft:textures/gui/advancements/backgrounds/stone.png"},"criteria":{"a":{"trigger":"minecraft:tick"},"b":{"trigger":"minecraft:tick"},"c":{"trigger":"minecraft:tick"}},"requirements":[["a","b"],["c"]]}"#;
        let a=Advancement::from_local("story/qa",json,&TagBake::default(),|_|None).unwrap();
        assert!(a.has_display);assert!(!a.hidden);
        assert_eq!(a.background.as_deref(),Some("minecraft:textures/gui/advancements/backgrounds/stone.png"));
        let mut p=Progress::default();
        assert_eq!(p.requirement_progress(&a),(0,2));
        p.obtained.insert(a.id.clone(),["a".into(),"b".into()].into_iter().collect());
        assert_eq!(p.requirement_progress(&a),(1,2));assert!(!p.completed(&a));
        p.obtained.get_mut(&a.id).unwrap().insert("c".into());
        assert_eq!(p.requirement_progress(&a),(2,2));assert!(p.completed(&a));
        let bad=std::str::from_utf8(json).unwrap().replace("textures/gui/advancements/backgrounds/stone.png","textures/../x.png");
        assert!(Advancement::from_local("story/qa",bad.as_bytes(),&TagBake::default(),|_|None).unwrap().background.is_none());
        println!("ADVANCEMENT_PROGRESS_UI_OK groups=2 alternative=1 complete=1 background=1 traversal_refused=1");
    }
    #[test]
    fn tidy_tree_preserves_spacing_midpoints_and_positions_on_reveal(){
        let mut rng=42u64;let mut tested=0;
        for t in 0..128{
            let mut entries=Vec::new();entries.push(node("tree/n000",None,true,false));
            for i in 1..64{
                rng=rng.wrapping_mul(6364136223846793005).wrapping_add(1);
                let parent=(rng>>(16+(t%9))) as usize % i;
                entries.push(node(&format!("tree/n{i:03}"),Some(&format!("minecraft:tree/n{parent:03}")),true,(i+t)%7==0));
            }
            let c=Catalog::new(entries).unwrap();let f=Forest::new(&c);assert_eq!(f.positions.len(),64);
            let mut columns=std::collections::BTreeMap::<u16,Vec<f32>>::new();
            for p in &f.positions{
                assert!(p.row.is_finite()&&p.row>=0.);
                columns.entry(p.column).or_default().push(p.row);
                let children:Vec<_>=f.positions.iter().filter(|n|n.parent==Some(p.advancement)).collect();
                if !children.is_empty(){
                    let first=children.iter().map(|n|n.row).fold(f32::INFINITY,f32::min);
                    let last=children.iter().map(|n|n.row).fold(f32::NEG_INFINITY,f32::max);
                    assert!((p.row-(first+last)*0.5).abs()<0.002,"centro {t} {p:?}");
                }
            }
            for rows in columns.values_mut(){
                rows.sort_by(f32::total_cmp);assert!(rows.windows(2).all(|w|w[1]-w[0]>=0.999),"sobreposição {t}");
            }
            let old=f.positions.clone();let mut progress=Progress::default();
            mark(&mut progress,"tree/n063");
            assert!(f.visibility(&c,&progress).iter().any(|v|*v));
            assert_eq!(f.positions,old);tested+=1;
        }
        println!("ADVANCEMENT_TIDY_TREE_OK forests={tested} nodes_per=64 no_overlap=1 midpoint=1 hidden_stable=1");
    }
}
