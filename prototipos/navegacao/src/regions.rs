//! Regiões por perfil: união somente quando os dois sentidos são executáveis.
use crate::graph::Node;
use std::collections::BTreeMap;

fn find(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}
pub(crate) fn assign(nodes: &mut [Node]) {
    let mut parent: Vec<usize> = (0..nodes.len()).collect();
    for (i, n) in nodes.iter().enumerate() {
        for e in &n.edges {
            if e.to <= i
                || nodes[e.to].chunk != n.chunk
                || !nodes[e.to].edges.iter().any(|b| b.to == i)
            {
                continue;
            }
            let x = find(&mut parent, i);
            let y = find(&mut parent, e.to);
            if x < y {
                parent[y] = x;
            } else {
                parent[x] = y;
            }
        }
    }
    let mut regions = BTreeMap::new();
    for (i, n) in nodes.iter_mut().enumerate() {
        let root = find(&mut parent, i);
        let next = regions.len() as u32;
        n.region = *regions.entry(root).or_insert(next);
    }
}
