use proptest::prelude::*;
use timeline::{Clip, EditError, EditGroup, EditOp, Ticks, Timeline};

const S: i64 = 705_600_000; // one second

fn clip(id: &str, track: &str, start: i64, dur: i64) -> Clip {
    Clip {
        id: id.into(),
        track_id: track.into(),
        asset_id: "A".into(),
        start: Ticks(start),
        source_in: Ticks(0),
        source_out: Ticks(dur),
        scene_id: None,
    }
}

fn insert(c: Clip) -> EditOp {
    EditOp::InsertClip { clip: c }
}

fn group(ops: Vec<EditOp>) -> EditGroup {
    EditGroup { ops }
}

fn track_total(t: &Timeline, track: &str) -> i64 {
    t.clips().filter(|c| c.track_id == track).map(|c| c.duration().0).sum()
}

fn assert_no_overlap(t: &Timeline) {
    let mut clips: Vec<&Clip> = t.clips().collect();
    clips.sort_by_key(|c| (c.track_id.clone(), c.start.0));
    for w in clips.windows(2) {
        if w[0].track_id == w[1].track_id {
            assert!(w[0].end().0 <= w[1].start.0, "overlap between {} and {}", w[0].id, w[1].id);
        }
    }
}

#[test]
fn revision_mismatch_is_rejected() {
    let mut t = Timeline::new();
    let err = t.apply_group(&group(vec![insert(clip("c1", "v1", 0, S))]), 7).unwrap_err();
    assert_eq!(err, EditError::RevisionMismatch { expected: 7, actual: 0 });
    assert_eq!(t.revision(), 0);
    assert_eq!(t.clips().count(), 0);
}

#[test]
fn failing_group_changes_nothing() {
    let mut t = Timeline::new();
    t.apply_group(&group(vec![insert(clip("c1", "v1", 0, S))]), 0).unwrap();
    let before = t.snapshot();
    let bad = group(vec![
        insert(clip("c2", "v1", 2 * S, S)),
        EditOp::RemoveClip { clip_id: "missing".into() },
    ]);
    assert_eq!(t.apply_group(&bad, 1).unwrap_err(), EditError::ClipNotFound("missing".into()));
    assert_eq!(t.snapshot(), before);
    assert_eq!(t.revision(), 1);
}

#[test]
fn overlapping_insert_is_rejected() {
    let mut t = Timeline::new();
    t.apply_group(&group(vec![insert(clip("c1", "v1", 0, 2 * S))]), 0).unwrap();
    let err = t.apply_group(&group(vec![insert(clip("c2", "v1", S, S))]), 1).unwrap_err();
    assert!(matches!(err, EditError::Overlap { .. }));
}

#[test]
fn split_creates_two_adjacent_clips() {
    let mut t = Timeline::new();
    t.apply_group(&group(vec![insert(clip("c1", "v1", S, 4 * S))]), 0).unwrap();
    t.apply_group(&group(vec![EditOp::SplitClip { clip_id: "c1".into(), at: Ticks(2 * S), new_clip_id: "c2".into() }]), 1)
        .unwrap();
    let left = t.clip("c1").unwrap();
    let right = t.clip("c2").unwrap();
    assert_eq!(left.end(), right.start);
    assert_eq!(right.source_in, left.source_out);
    assert_eq!(track_total(&t, "v1"), 4 * S);
}

#[test]
fn split_outside_clip_is_invalid() {
    let mut t = Timeline::new();
    t.apply_group(&group(vec![insert(clip("c1", "v1", 0, S))]), 0).unwrap();
    let err = t
        .apply_group(&group(vec![EditOp::SplitClip { clip_id: "c1".into(), at: Ticks(S), new_clip_id: "c2".into() }]), 1)
        .unwrap_err();
    assert_eq!(err, EditError::InvalidRange);
}

fn arb_op() -> impl Strategy<Value = EditOp> {
    let id = prop::sample::select(vec!["c0", "c1", "c2", "c3", "c4", "c5"]);
    let track = prop::sample::select(vec!["v1", "v2"]);
    let t = 0i64..20;
    prop_oneof![
        (id.clone(), track.clone(), t.clone(), 1i64..6)
            .prop_map(|(i, tr, s, d)| insert(clip(i, tr, s * S, d * S))),
        (id.clone(), 0i64..3, 1i64..6).prop_map(|(i, a, b)| EditOp::TrimClip {
            clip_id: i.into(),
            in_ticks: Ticks(a * S),
            out_ticks: Ticks((a + b) * S)
        }),
        (id.clone(), t.clone(), id.clone()).prop_map(|(i, at, n)| EditOp::SplitClip {
            clip_id: i.into(),
            at: Ticks(at * S),
            new_clip_id: n.into()
        }),
        (id.clone(), track, t).prop_map(|(i, tr, s)| EditOp::MoveClip {
            clip_id: i.into(),
            track_id: tr.into(),
            start: Ticks(s * S)
        }),
        id.prop_map(|i| EditOp::RemoveClip { clip_id: i.into() }),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    fn apply_then_undo_restores_exactly_and_never_overlaps(ops in prop::collection::vec(arb_op(), 1..40)) {
        let mut t = Timeline::new();
        let mut history = vec![t.snapshot()];
        for op in ops {
            let before = t.snapshot();
            let rev = t.revision();
            match t.apply_group(&group(vec![op]), rev) {
                Ok(new_rev) => {
                    prop_assert_eq!(new_rev, rev + 1);
                    assert_no_overlap(&t);
                    history.push(t.snapshot());
                }
                Err(_) => {
                    prop_assert_eq!(t.snapshot(), before);
                    prop_assert_eq!(t.revision(), rev);
                }
            }
        }
        history.pop();
        while let Some(expected) = history.pop() {
            t.undo().unwrap();
            prop_assert_eq!(t.snapshot(), expected);
        }
        prop_assert_eq!(t.undo().unwrap_err(), EditError::NothingToUndo);
    }

    #[test]
    fn split_preserves_track_duration(start in 0i64..10, dur in 2i64..8, cut in 1i64..7) {
        prop_assume!(cut < dur);
        let mut t = Timeline::new();
        t.apply_group(&group(vec![insert(clip("c1", "v1", start * S, dur * S))]), 0).unwrap();
        let before = track_total(&t, "v1");
        t.apply_group(&group(vec![EditOp::SplitClip {
            clip_id: "c1".into(), at: Ticks((start + cut) * S), new_clip_id: "c2".into()
        }]), 1).unwrap();
        prop_assert_eq!(track_total(&t, "v1"), before);
    }
}

#[test]
fn contract_ops_convert_both_ways() {
    let raw = include_str!("../../../packages/contracts/fixtures/edit_ops.valid.json");
    let ops: Vec<contracts::EditOp> = serde_json::from_str(raw).unwrap();
    for op in ops {
        let internal = EditOp::try_from(op.clone()).unwrap();
        let back = contracts::EditOp::try_from(internal).unwrap();
        assert_eq!(serde_json::to_value(&back).unwrap(), serde_json::to_value(&op).unwrap());
    }
}
