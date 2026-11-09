//! Pure optional preparation work/budget/error semantics, no files/services/SDL.
use super::{BYTE_LIMIT, run};
use crate::gameplay::{asset_error, runtime_error};
use core::cell::Cell;

/// The production decoder/cache path remains exact: budget misses are not
/// negative cached, warm images are not uploaded twice and strict use still errs.
#[test]
fn prepared_native_art_matches_lazy_pixels_and_budget_misses_remain_loadable() {
    let result =
        crate::gameplay::runtime::test_support::with_canvas((160_u32, 120_u32), |canvas| {
            let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");
            let creator = canvas.texture_creator();
            let mut prepared = super::super::GameplayTextures::load(&root, &creator, true)
                .map_err(|error| error.to_string())?;
            let mut lazy = super::super::GameplayTextures::load(&root, &creator, true)
                .map_err(|error| error.to_string())?;
            let name = "upbt13.rim";
            assert_eq!(
                prepared
                    .load_dynamic_ui_bounded(name, 1_usize)
                    .map_err(|error| error.to_string())?,
                0_usize,
                "over-budget preparation leaves native storage unallocated"
            );
            assert!(
                !prepared.dynamic_ui.contains_key(name),
                "budget miss is not a fake cached image"
            );
            let report = prepared.prepare_ui_images(2_u32, [name]);
            assert_eq!(
                report.loaded, 1_usize,
                "first paint reference uploaded during loading"
            );
            assert!(
                report.bytes > 0_usize && report.bytes <= BYTE_LIMIT,
                "actual original RGBA charged to fixed budget"
            );
            let first = prepared
                .dynamic_ui
                .get(name)
                .ok_or("prepared native source missing")?
                .raw();
            let warm = prepared.prepare_ui_images(2_u32, [name]);
            assert_eq!(
                (warm.loaded, warm.bytes),
                (0_usize, 0_usize),
                "warm source never allocated/uploaded again"
            );
            assert_eq!(
                prepared
                    .dynamic_ui(name)
                    .map_err(|error| error.to_string())?
                    .ok_or("normal source missing")?
                    .raw(),
                first,
                "ordinary first paint uses prepared native owner"
            );
            let mut captures = Vec::new();
            for textures in [&mut lazy, &mut prepared] {
                canvas.set_draw_color(sdl2::pixels::Color::RGB(17_u8, 31_u8, 47_u8));
                canvas.clear();
                let source = textures
                    .dynamic_ui(name)
                    .map_err(|error| error.to_string())?
                    .ok_or("actual source unavailable")?;
                canvas.copy(
                    source,
                    None,
                    sdl2::rect::Rect::new(7_i32, 9_i32, 75_u32, 75_u32),
                )?;
                captures.push(canvas.read_pixels(None, sdl2::pixels::PixelFormatEnum::RGBA32)?);
            }
            assert_eq!(
                captures[0_usize], captures[1_usize],
                "complete source art/alpha/sampling/outside pixels unchanged by startup timing"
            );
            let missing = "synthetic-absent-unused-ui-for-test.rim";
            let optional = prepared.prepare_ui_images(2_u32, [missing]);
            assert_eq!(
                optional.missing, 1_usize,
                "unused missing state reported without failing startup"
            );
            assert!(
                prepared.dynamic_ui(missing).is_err(),
                "strict actual use retains original missing-asset error"
            );
            assert!(
                !prepared.dynamic_ui.contains_key(missing),
                "optional failures cannot poison lazy lookup"
            );
            let gated = prepared.prepare_ui_images(canvas.info().flags, ["uptg04e.rim"]);
            assert_eq!(
                gated.attempted, 0_usize,
                "ordinary software renderer remains lazy"
            );
            let mut absent = super::super::GameplayTextures::without_assets_for_test();
            let missing_creator = absent.prepare_ui_images(2_u32, [name]);
            assert_eq!(
                missing_creator.attempted, 0_usize,
                "no creator performs no file/native work"
            );
            Ok(())
        });
    assert!(
        result.is_ok(),
        "exact optional native preparation: {result:?}"
    );
}

/// Source references are prepared before drawing, deduplication belongs to the
/// inventory; already resident and skipped images charge no new GPU bytes.
#[test]
fn startup_preparation_runs_loader_with_remaining_pixel_budget() {
    let calls = Cell::new(0_usize);
    let report = run(["a.rim", "cached.rim", "b.rim"], |name, remaining| {
        calls.set(calls.get().saturating_add(1_usize));
        if name == "a.rim" {
            assert_eq!(remaining, BYTE_LIMIT, "initial pixel-byte budget");
            Ok(100_usize)
        } else {
            assert_eq!(
                remaining,
                BYTE_LIMIT.saturating_sub(100_usize),
                "only new uploaded pixels consume budget"
            );
            Ok(0_usize)
        }
    });
    assert_eq!(
        calls.get(),
        3_usize,
        "initial source controls must be ready before their first paint"
    );
    assert_eq!(
        (report.attempted, report.loaded, report.bytes),
        (3_usize, 1_usize, 100_usize),
        "only successful new native uploads counted"
    );
    assert!(
        !report.stopped,
        "ordinary missing-size/cache hits do not abort optional preparation"
    );
}
/// Optional source absence does not silently redefine actual-use strict errors;
/// runtime failure stops proactive allocation without retrying every later name.
#[test]
fn optional_assets_skip_but_native_runtime_failure_stops_preparation() {
    let calls = Cell::new(0_usize);
    let report = run(
        ["missing.rim", "good.rim", "failed.rim", "never.rim"],
        |name, _remaining| {
            calls.set(calls.get().saturating_add(1_usize));
            match name {
                "missing.rim" => Err(asset_error(
                    "synthetic absent inactive-state asset".to_owned(),
                )),
                "good.rim" => Ok(16_usize),
                _ => Err(runtime_error(
                    "synthetic native allocation failure".to_owned(),
                )),
            }
        },
    );
    assert_eq!(
        calls.get(),
        3_usize,
        "runtime failure cannot cause a proactive allocation storm"
    );
    assert_eq!(
        (report.missing, report.loaded, report.bytes),
        (1_usize, 1_usize, 16_usize),
        "optional asset and completed image kept distinct"
    );
    assert!(report.stopped, "failed native preparation is explicit");
}
/// Fixed byte and reference limits stop additional I/O/allocation before requests.
#[test]
fn source_reference_and_byte_limits_bound_startup_work() {
    let calls = Cell::new(0_usize);
    let report = run(["full.rim", "never.rim"], |_, remaining| {
        calls.set(calls.get().saturating_add(1_usize));
        Ok(remaining)
    });
    assert_eq!(
        calls.get(),
        1_usize,
        "exhausted bytes stop even the next provider call"
    );
    assert_eq!(report.bytes, BYTE_LIMIT, "fixed native-pixel byte budget");
    let names = core::iter::repeat_n("cached.rim", 1024_usize);
    let references = run(names, |_, _| Ok(0_usize));
    assert_eq!(
        references.attempted, 256_usize,
        "cached/invalid entries cannot create unbounded startup work"
    );
}
