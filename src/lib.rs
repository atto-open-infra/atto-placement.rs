//! Deterministic placement from an authorized membership snapshot.
use std::collections::BTreeSet;
#[derive(Clone)]
pub struct Node {
    pub id: String,
    pub zone: String,
    pub ready: bool,
    pub tenants: BTreeSet<String>,
    pub capabilities: BTreeSet<String>,
    pub free_memory: u64,
    pub free_cpu: u32,
    pub load_per_mille: u16,
}
pub struct Request {
    pub tenant: String,
    pub capabilities: BTreeSet<String>,
    pub memory: u64,
    pub cpu: u32,
    pub replicas: usize,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    DuplicateNode,
    InsufficientCapacity,
    InsufficientZones,
}
pub fn select(nodes: &[Node], request: &Request) -> Result<Vec<String>, Error> {
    if nodes.len() > 4096
        || request.tenant.is_empty()
        || request.cpu == 0
        || request.memory == 0
        || !(1..=32).contains(&request.replicas)
    {
        return Err(Error::Invalid);
    }
    let mut ids = BTreeSet::new();
    let mut eligible = Vec::new();
    for n in nodes {
        if n.id.is_empty() || n.id.len() > 128 || n.zone.is_empty() || n.load_per_mille > 1000 {
            return Err(Error::Invalid);
        }
        if !ids.insert(&n.id) {
            return Err(Error::DuplicateNode);
        }
        if n.ready
            && n.tenants.contains(&request.tenant)
            && request.capabilities.is_subset(&n.capabilities)
            && n.free_memory >= request.memory
            && n.free_cpu >= request.cpu
        {
            eligible.push(n)
        }
    }
    if eligible.len() < request.replicas {
        return Err(Error::InsufficientCapacity);
    }
    eligible.sort_by(|a, b| {
        a.load_per_mille
            .cmp(&b.load_per_mille)
            .then_with(|| a.id.cmp(&b.id))
    });
    let mut zones = BTreeSet::new();
    let mut selected = Vec::new();
    for n in eligible {
        if zones.insert(&n.zone) {
            selected.push(n.id.clone());
            if selected.len() == request.replicas {
                return Ok(selected);
            }
        }
    }
    Err(Error::InsufficientZones)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn node(id: &str, zone: &str, load: u16) -> Node {
        Node {
            id: id.into(),
            zone: zone.into(),
            ready: true,
            tenants: BTreeSet::from(["a".into()]),
            capabilities: BTreeSet::from(["isolated".into()]),
            free_memory: 10,
            free_cpu: 1,
            load_per_mille: load,
        }
    }
    #[test]
    fn hard_constraints_precede_scoring() {
        let r = Request {
            tenant: "a".into(),
            capabilities: BTreeSet::from(["isolated".into()]),
            memory: 10,
            cpu: 1,
            replicas: 2,
        };
        let mut nodes = [
            node("b", "east", 100),
            node("a", "east", 100),
            node("c", "west", 900),
            node("d", "north", 1),
        ];
        nodes[3].tenants.clear();
        assert_eq!(select(&nodes, &r).unwrap(), ["a", "c"]);
        nodes.reverse();
        assert_eq!(select(&nodes, &r).unwrap(), ["a", "c"]);
        nodes[1].ready = false;
        assert_eq!(select(&nodes, &r), Err(Error::InsufficientZones));
        nodes[2].capabilities.clear();
        assert_eq!(select(&nodes, &r), Err(Error::InsufficientCapacity));
        nodes[2].id = "b".into();
        assert_eq!(select(&nodes, &r), Err(Error::DuplicateNode));
    }
}
