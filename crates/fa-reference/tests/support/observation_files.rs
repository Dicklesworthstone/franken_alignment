//! Evidence in real files for the plans of `observation_plans.rs`, for the tests that measure costs.
#![allow(dead_code)]

use crate::observation_plans::*;
use fa_reference::{
    full_input::ActualHelperInput,
    observation_algebra::{
        DecodeLaw, LawDeclaration, ReadWitness, WitnessSet,
        physical_plan::PhysicalOperatorKind,
        plan_run::{PlanSource, PlanWork},
    },
    witness::WitnessSnapshot,
};
use std::path::{Path, PathBuf};

pub const CAPTURED: usize = 1024;
/// Pairs of a length and a byte.
pub const PACKED: usize = 1024;
const RUN: u8 = 32;
pub const UNPACKED: usize = PACKED / 2 * RUN as usize;
pub const SHOWN: usize = 8 * 1024;
/// What `refinement` asks for.
pub const REFINED: usize = 16;

/// A folder with the evidence. It is gone when the test ends.
pub struct Evidence(pub PathBuf);

impl Drop for Evidence {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Evidence {
    pub fn new(test: &str) -> Self {
        let path = std::env::temp_dir().join(format!("fa-{test}-{}", std::process::id()));
        std::fs::create_dir(&path).expect("a new directory");
        let packed: Vec<u8> = (0..PACKED / 2)
            .flat_map(|index| [RUN, (index % 251) as u8])
            .collect();
        for (name, bytes) in [
            ("captured", vec![7; CAPTURED]),
            ("packed", packed),
            ("shown", vec![b'?'; SHOWN - PROFILE_BYTES.len()]),
            ("refined", vec![3; REFINED]),
        ] {
            std::fs::write(path.join(name), bytes).expect(name);
        }
        Self(path)
    }
}

/// Reads the files, and counts for itself what it hands out.
#[derive(Clone)]
pub struct Files<'a> {
    pub root: &'a Path,
    /// What the first probe measures. Its bound is 5.
    pub margin: i64,
    pub handed_out: PlanWork,
}

impl<'a> Files<'a> {
    pub fn of(evidence: &'a Evidence, margin: i64) -> Self {
        Self {
            root: &evidence.0,
            margin,
            handed_out: PlanWork::default(),
        }
    }

    fn read(&self, name: &str) -> Option<Vec<u8>> {
        std::fs::read(self.root.join(name)).ok()
    }
}

impl PlanSource for Files<'_> {
    fn capture(&mut self, _source_id: u64, _source_generation: u64) -> Option<Vec<u8>> {
        let captured = self.read("captured")?;
        self.handed_out.bytes_read += captured.len();
        Some(captured)
    }

    /// Nobody sends anything here.
    fn receive(&mut self, _source_id: u64, _source_generation: u64) -> Option<Vec<u8>> {
        None
    }

    fn object(&mut self, _object_id: u64, _law: DecodeLaw) -> Option<(Vec<u8>, Vec<u8>)> {
        let packed = self.read("packed")?;
        let mut unpacked = Vec::new();
        for pair in packed.as_chunks::<2>().0 {
            unpacked.resize(unpacked.len() + usize::from(pair[0]), pair[1]);
        }
        self.handed_out.bytes_read += packed.len();
        self.handed_out.bytes_decoded += unpacked.len();
        Some((packed, unpacked))
    }

    fn snapshot(&mut self) -> Option<WitnessSnapshot> {
        None
    }

    fn similar(&mut self, _query_id: u64, _at_most: usize) -> Option<Vec<u64>> {
        None
    }

    fn refinement(
        &mut self,
        _parent: &WitnessSet,
        _law: LawDeclaration,
    ) -> Option<Vec<ReadWitness>> {
        let value = self.read("refined")?;
        self.handed_out.bytes_refined += value.len();
        Some(vec![ReadWitness::ExactValue {
            key: 1,
            version: 1,
            value,
            role_id: 2,
        }])
    }

    fn margin(&mut self, probe_id: u64, decoded: &[u8]) -> Option<i64> {
        assert_eq!(decoded.len(), UNPACKED);
        Some(if probe_id == 71 { self.margin } else { -8 })
    }

    fn judge_input(&mut self, profile_id: u64, bytes: usize) -> Option<ActualHelperInput> {
        assert_eq!(self.read("shown")?.len() + PROFILE_BYTES.len(), bytes);
        self.handed_out.bytes_read += bytes;
        self.handed_out.judge_inputs += 1;
        judge_input(profile_id, bytes, b'?')
    }
}

/// The same steps, with the sizes of the files.
pub fn for_files(mut steps: Vec<Step>) -> Vec<Step> {
    for (operator, _) in &mut steps {
        match operator {
            PhysicalOperatorKind::Tap { bytes, .. } => *bytes = CAPTURED,
            PhysicalOperatorKind::Decode {
                encoded_bytes,
                decoded_bytes,
                ..
            } => (*encoded_bytes, *decoded_bytes) = (PACKED, UNPACKED),
            PhysicalOperatorKind::JudgeIndependent {
                submitted_bytes, ..
            } => *submitted_bytes = SHOWN,
            _ => {}
        }
    }
    steps
}
