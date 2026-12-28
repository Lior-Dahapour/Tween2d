//! [`SkeletonTicket`]: a skeleton's place in the table of skeleton rows.

use bytemuck::{Pod, Zeroable};

/// A skeleton's place in the table of skeleton rows, held while it is on the GPU.
///
/// Not its `Entity`: tickets have no gaps, so the table, sent every frame, stays short.
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Pod, Zeroable)]
pub struct SkeletonTicket(u32);

impl SkeletonTicket {
    /// Not a skeleton's yet: past any table.
    pub const UNSET: Self = Self(u32::MAX);

    /// Its place in the table.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// Hands out tickets; one given back goes to the next who takes one.
#[derive(Debug, Default)]
pub(crate) struct SkeletonTickets {
    free: Vec<SkeletonTicket>,
    /// How many different tickets exist.
    count: u32,
}

impl SkeletonTickets {
    pub(crate) fn take(&mut self) -> SkeletonTicket {
        self.free.pop().unwrap_or_else(|| {
            let ticket = SkeletonTicket(self.count);
            self.count += 1;
            ticket
        })
    }

    /// How many lines a table with every ticket has.
    pub(crate) fn count(&self) -> usize {
        self.count as usize
    }

    pub(crate) fn give_back(&mut self, ticket: SkeletonTicket) {
        self.free.push(ticket);
    }
}
