use crate::graph::{Node, Portal};

pub(crate) fn crossings(nodes: &[Node]) -> Vec<Portal> {
    let mut p = Vec::new();
    for (from, n) in nodes.iter().enumerate() {
        for e in &n.edges {
            if nodes[e.to].chunk != n.chunk {
                p.push(Portal {
                    from,
                    to: e.to,
                    cost: e.cost,
                });
            }
        }
    }
    p
}
