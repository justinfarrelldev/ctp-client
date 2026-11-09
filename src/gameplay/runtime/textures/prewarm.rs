//! Bounded optional native preparation, never authority or visible rendering.
use super::{GameplayTextures, retained, texture_from_rgba};
use crate::gameplay::GameplayError;
/// Fixed new native-image pixels; existing cached art is not charged again.
const BYTE_LIMIT: usize = 4_usize * 1024_usize * 1024_usize;
/// Optional preparation result contains counts only, never private game data.
#[derive(Debug, Default)]
pub(in crate::gameplay::runtime) struct Report {
    /// Unique references attempted by this startup pass.
    pub attempted: usize,
    /// New images completely uploaded before gameplay.
    pub loaded: usize,
    /// Exact newly uploaded source RGBA bytes.
    pub bytes: usize,
    /// Missing optional references, still errors on actual strict use.
    pub missing: usize,
    /// Native errors stopped optional work; ordinary lazy path stays available.
    pub stopped: bool,
}
/// Startup-only work seam; no visible painting or substituted UI data.
fn run<'name>(
    names: impl IntoIterator<Item = &'name str>,
    mut load: impl FnMut(&str, usize) -> Result<usize, GameplayError>,
) -> Report {
    let mut report = Report::default();
    for name in names.into_iter().take(256_usize) {
        let remaining = BYTE_LIMIT.saturating_sub(report.bytes);
        if remaining == 0_usize {
            break;
        }
        report.attempted = report.attempted.saturating_add(1_usize);
        match load(name, remaining) {
            Ok(bytes) if bytes <= remaining => {
                report.bytes = report.bytes.saturating_add(bytes);
                if bytes > 0_usize {
                    report.loaded = report.loaded.saturating_add(1_usize);
                }
            }
            Err(GameplayError::Asset { .. }) => {
                report.missing = report.missing.saturating_add(1_usize);
            }
            Ok(_) | Err(
                GameplayError::Runtime { .. }
                | GameplayError::Setup { .. }
                | GameplayError::Rejected { .. },
            ) => {
                report.stopped = true;
                break;
            }
        }
    }
    report
}
impl GameplayTextures<'_> {
    /// Startup-only optional source art, sharing the ordinary lazy loader/cache.
    pub(in crate::gameplay::runtime) fn prepare_ui_images<'name>(
        &mut self,
        flags: u32,
        names: impl IntoIterator<Item = &'name str>,
    ) -> Report {
        if self.creator.is_none() || flags & 2_u32 == 0_u32 {
            return Report::default();
        }
        run(names, |name, remaining| {
            self.load_dynamic_ui_bounded(name, remaining)
        })
    }
    /// Identical source/decode/strict/opacity/upload path for proactive and actual
    /// drawing. A budget skip/missing optional image never poisons the lazy cache.
    pub(super) fn load_dynamic_ui_bounded(
        &mut self,
        name: &str,
        remaining: usize,
    ) -> Result<usize, GameplayError> {
        let Some(creator) = self.creator else {
            return Ok(0_usize);
        };
        if self.dynamic_ui.contains_key(name) {
            return Ok(0_usize);
        }
        let image = match self.pictures.load(name) {
            Ok(image) => image,
            Err(error) if self.strict => return Err(error),
            Err(_) => return Ok(0_usize),
        };
        let bytes = image.data.len();
        if bytes > remaining {
            return Ok(0_usize);
        }
        retained::patterns::note(self, retained::patterns::Source::Dynamic(name), &image);
        let texture = texture_from_rgba(creator, &image)?;
        self.dynamic_ui.insert(name.to_owned(), texture);
        Ok(bytes)
    }
}
/// Memory-only provider budget/error regressions.
#[cfg(test)]
mod tests;
