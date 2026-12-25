// Cache local de uma coluna: os quatro lerps no eixo X dependem
// apenas da banda grossa de Y. Interpolação Y e Z conserva a ordem
// exata da referência, e a consulta continua lazy por campo.
#[derive(Copy,Clone)]
struct ColumnBand {
    gy:usize,
    x:[f32;4],
}
struct CaveColumn<'a> {
    fields:[&'a CoarseField;7],
    lx:i32,lz:i32,
    gx:usize,gz:usize,fx:f32,fz:f32,
    bands:[ColumnBand;7],
}
impl<'a> CaveColumn<'a> {
    fn new<const CACHE:bool>(fields:&'a CaveFields,lx:i32,lz:i32)->Self {
        Self {
            fields:[&fields.tunnel_a,&fields.tunnel_b,&fields.noodle_a,&fields.noodle_b,&fields.cheese,&fields.pillar,&fields.pockets],
            lx,lz,gx:(lx/STEP) as usize,gz:(lz/STEP) as usize,
            fx:if CACHE {smooth((lx%STEP) as f32/STEP as f32)} else {0.},
            fz:if CACHE {smooth((lz%STEP) as f32/STEP as f32)} else {0.},
            bands:[ColumnBand{gy:usize::MAX,x:[0.;4]};7],
        }
    }
    #[inline]
    fn at<const CACHE:bool>(&mut self,field:usize,y:i32)->f32 {
        let f=self.fields[field];
        if !CACHE{return f.at(self.lx,y,self.lz);}
        let gy=(y/STEP) as usize;
        let band=&mut self.bands[field];
        let lerp=|a:f32,b:f32,t:f32|a+(b-a)*t;
        if band.gy!=gy {
            let i=(gy*GRID_XZ+self.gz)*GRID_XZ+self.gx;
            let values=&f.values;
            let x=|i:usize|lerp(values[i],values[i+1],self.fx);
            band.x=[x(i),x(i+GRID_XZ*GRID_XZ),x(i+GRID_XZ),x(i+GRID_XZ*GRID_XZ+GRID_XZ)];
            band.gy=gy;
        }
        let fy=smooth((y%STEP) as f32/STEP as f32);
        let [x00,x10,x01,x11]=band.x;
        lerp(lerp(x00,x10,fy),lerp(x01,x11,fy),self.fz)
    }
}

fn is_cave_cached<const CACHE:bool>(column:&mut CaveColumn<'_>, y:i32, surface:i32) -> bool {
    if y < 2 || y > surface - 1 {
        return false;
    }
    let tunnel = (column.at::<CACHE>(0,y) - 0.5).abs() < 0.058
        && (column.at::<CACHE>(1,y) - 0.5).abs() < 0.058;
    let noodle = (column.at::<CACHE>(2,y) - 0.5).abs() < 0.034
        && (column.at::<CACHE>(3,y) - 0.5).abs() < 0.034;
    // Caverna ampla: mais comum e maior em profundidade; pilar de
    // pedra sobra onde o campo de pilares é alto (estalagmite/coluna).
    let cheese_limit = if y < DEEPSLATE_Y {
        0.72
    } else if y < SEA_LEVEL - 24 {
        0.77
    } else {
        0.83
    };
    let cheese = y < surface - 8
        && column.at::<CACHE>(4,y) > cheese_limit
        && column.at::<CACHE>(5,y) < 0.82;
    if y > surface - 4 {
        // Boca de caverna: só túnel/noodle forte abre na superfície, e
        // só onde o campo de pilares (reusado como ruído de entrada)
        // permite — entrada é evento, não cratera em toda colina.
        return (tunnel || noodle) && column.at::<CACHE>(5,y) > 0.55;
    }
    tunnel || noodle || cheese
}

