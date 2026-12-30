//! What the planners hold in memory. Every list has its final length from the start,
//! so the sizes of the graph alone say how many bytes a plan needs.

use super::super::{Edge, GraphSpec, Node, NodeKind};
use crate::Error;
use std::ops::Range;

/// Two marks of a search. Positions of arcs and vertices stay below both.
const UNSEEN: u32 = u32::MAX;
const ROOT: u32 = u32::MAX - 1;

/// One declared edge, seen from the node where it begins. Parallel edges keep their
/// own steps.
#[derive(Clone, Copy, Debug)]
pub(super) struct Step {
    pub(super) to: u32,
    pub(super) edge: u32,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Arc {
    pub(super) to: u32,
    /// The position of the opposite arc.
    pub(super) reverse: u32,
    pub(super) remaining: u64,
}

/// The sizes of a plan, before anything of it is allocated.
#[derive(Clone, Copy, Debug)]
pub(super) struct Layout {
    pub(super) arcs: usize,
    pub(super) projection_bytes: usize,
    /// The prices, the marks of the blocked nodes and the two lists of a search.
    pub(super) search_bytes: usize,
    pub(super) residual_bytes: usize,
}

impl Layout {
    /// None: the positions or the bytes cannot be counted.
    pub(super) const fn new(
        nodes: usize,
        edges: usize,
        terminals: usize,
        gates: usize,
    ) -> Option<Self> {
        let (nodes, edges) = (nodes as u128, edges as u128);
        let position = size_of::<u32>() as u128;
        let arcs = 2 * (nodes + edges + terminals as u128);
        let vertices = 2 * nodes + 2;
        let projection = (nodes + 2) * position + edges * size_of::<Step>() as u128;
        let search = 2 * vertices * position
            + nodes * size_of::<bool>() as u128
            + gates as u128 * size_of::<u64>() as u128;
        let residual = (vertices + 2) * position + arcs * size_of::<Arc>() as u128;
        if arcs >= ROOT as u128 || projection + search + residual > isize::MAX as u128 {
            return None;
        }
        Some(Self {
            arcs: arcs as usize,
            projection_bytes: projection as usize,
            search_bytes: search as usize,
            residual_bytes: residual as usize,
        })
    }

    /// All of it is held at the same time.
    pub(super) const fn bytes(&self) -> usize {
        self.projection_bytes + self.search_bytes + self.residual_bytes
    }
}

/// A list of its final length. Too little memory is a refusal, not an abort.
pub(super) fn filled<T: Clone>(len: usize, value: T) -> Result<Vec<T>, Error> {
    let mut list = Vec::new();
    list.try_reserve_exact(len).map_err(|_| Error::Limit)?;
    list.resize(len, value);
    Ok(list)
}

/// Rows of different lengths, one after the other in one list. Each row keeps the order
/// in which it was filled.
#[derive(Debug)]
pub(super) struct Rows<T> {
    /// Two more than there are rows. While the rows are filled, the entry after that of
    /// a row says where its next item goes; in the end it says where the row ends.
    pub(super) ends: Vec<u32>,
    pub(super) items: Vec<T>,
}

impl<T: Copy> Rows<T> {
    /// Space for one item for each of the owners, which are the numbers of their rows.
    fn new(rows: usize, owners: impl Iterator<Item = usize>, empty: T) -> Result<Self, Error> {
        let mut ends = filled(rows + 2, 0_u32)?;
        for row in owners {
            ends[row + 2] += 1;
        }
        let mut items = 0;
        for end in &mut ends[2..] {
            items += *end;
            *end = items;
        }
        Ok(Self {
            ends,
            items: filled(items as usize, empty)?,
        })
    }

    fn put(&mut self, row: usize, item: T) -> u32 {
        let position = self.ends[row + 1];
        self.items[position as usize] = item;
        self.ends[row + 1] += 1;
        position
    }

    /// The positions of a row, when all rows are filled.
    pub(super) fn range(&self, row: usize) -> Range<usize> {
        self.ends[row] as usize..self.ends[row + 1] as usize
    }
}

/// The place of a node in the declaration, which is sorted and names every node it uses.
pub(super) fn ordinal(spec: &GraphSpec, id: u64) -> usize {
    spec.nodes.partition_point(|node| node.id < id)
}

/// Every edge of the declaration, by the node where it begins.
pub(super) fn project(spec: &GraphSpec) -> Result<Rows<Step>, Error> {
    let owners = spec.edges.iter().map(|edge| ordinal(spec, edge.from));
    let mut rows = Rows::new(spec.nodes.len(), owners, Step { to: 0, edge: 0 })?;
    for (index, edge) in spec.edges.iter().enumerate() {
        let step = Step {
            to: ordinal(spec, edge.to) as u32,
            edge: index as u32,
        };
        rows.put(ordinal(spec, edge.from), step);
    }
    Ok(rows)
}

/// What a search has found, in that order, and the step or arc that led there.
#[derive(Debug)]
pub(super) struct Search {
    pub(super) by: Vec<u32>,
    pub(super) found: Vec<u32>,
    next: usize,
}

impl Search {
    pub(super) fn new(vertices: usize) -> Result<Self, Error> {
        let mut found = Vec::new();
        found
            .try_reserve_exact(vertices)
            .map_err(|_| Error::Limit)?;
        Ok(Self {
            by: filled(vertices, UNSEEN)?,
            found,
            next: 0,
        })
    }

    pub(super) fn begin(&mut self) {
        self.by.fill(UNSEEN);
        self.found.clear();
        self.next = 0;
    }

    pub(super) fn seen(&self, vertex: usize) -> bool {
        self.by[vertex] != UNSEEN
    }

    /// Only the first way to a vertex counts, so the list never grows.
    fn mark(&mut self, vertex: usize, by: u32) {
        if self.by[vertex] == UNSEEN {
            self.by[vertex] = by;
            self.found.push(vertex as u32);
        }
    }

    pub(super) fn root(&mut self, vertex: usize) {
        self.mark(vertex, ROOT);
    }

    pub(super) fn find(&mut self, vertex: usize, by: usize) {
        self.mark(vertex, by as u32);
    }

    /// The next vertex whose row is still to be read.
    pub(super) fn take(&mut self) -> Option<usize> {
        let vertex = *self.found.get(self.next)?;
        self.next += 1;
        Some(vertex as usize)
    }

    /// The step or arc that led here. None: the search began here or never came.
    pub(super) fn by(&self, vertex: usize) -> Option<usize> {
        let by = self.by[vertex];
        (by < ROOT).then_some(by as usize)
    }
}

#[derive(Debug)]
pub(super) struct Residual {
    pub(super) rows: Rows<Arc>,
}

impl Residual {
    /// Arcs as beginning, end and capacity. Each gets an opposite one without capacity.
    pub(super) fn new(
        vertices: usize,
        arcs: impl Iterator<Item = (usize, usize, u64)> + Clone,
    ) -> Result<Self, Error> {
        let empty = Arc {
            to: 0,
            reverse: 0,
            remaining: 0,
        };
        let owners = arcs.clone().flat_map(|(from, to, _)| [from, to]);
        let mut rows = Rows::new(vertices, owners, empty)?;
        for (from, to, capacity) in arcs {
            // Vertex splitting means even a self-loop in the original graph has
            // distinct residual endpoints. Reverse slots never alias their forward.
            debug_assert_ne!(from, to);
            let forward = Arc {
                to: to as u32,
                reverse: 0,
                remaining: capacity,
            };
            let forward = rows.put(from, forward);
            let reverse = Arc {
                to: from as u32,
                reverse: forward,
                remaining: 0,
            };
            rows.items[forward as usize].reverse = rows.put(to, reverse);
        }
        Ok(Self { rows })
    }

    /// Every node becomes an entrance and an exit, with the price of its gate between
    /// them. Behind them come one vertex before all actors and one after all sinks.
    /// The units are the prices of the enforcers in the order of the declaration.
    pub(super) fn of(spec: &GraphSpec, units: &[u64], infinity: u64) -> Result<Self, Error> {
        let source = 2 * spec.nodes.len();
        let node = |(index, node): (usize, &Node)| {
            let gate = spec
                .enforcers
                .binary_search_by_key(&node.id, |gate| gate.node);
            let price = gate.map_or(infinity, |gate| units[gate]);
            let terminal = match node.kind {
                NodeKind::Actor => Some((source, 2 * index, infinity)),
                NodeKind::Sink => Some((2 * index + 1, source + 1, infinity)),
                _ => None,
            };
            [Some((2 * index, 2 * index + 1, price)), terminal]
        };
        let edge = |edge: &Edge| {
            let from = 2 * ordinal(spec, edge.from) + 1;
            (from, 2 * ordinal(spec, edge.to), infinity)
        };
        let nodes = spec.nodes.iter().enumerate().flat_map(node).flatten();
        Self::new(source + 2, nodes.chain(spec.edges.iter().map(edge)))
    }

    /// The vertex where an arc begins.
    pub(super) fn origin(&self, arc: usize) -> usize {
        let reverse = self.rows.items[arc].reverse;
        self.rows.items[reverse as usize].to as usize
    }

    /// Send this much along an arc, so that as much can come back.
    pub(super) fn push(&mut self, arc: usize, amount: u64) -> Result<(), Error> {
        let forward = &mut self.rows.items[arc];
        forward.remaining = forward
            .remaining
            .checked_sub(amount)
            .ok_or(Error::Binding)?;
        let reverse = forward.reverse as usize;
        let reverse = &mut self.rows.items[reverse];
        reverse.remaining = reverse
            .remaining
            .checked_add(amount)
            .ok_or(Error::Overflow)?;
        Ok(())
    }
}
