//! Original source-archive inventory;555/565/localized namespaces stay independent.
use super::ArchiveDescriptor;
use crate::config::GameVersion;
/// Compatibility inventory; CTP2 remains the active target.
const CTP1:[ArchiveDescriptor;11_usize]=[
ArchiveDescriptor{relative_path:"ctp_data/default/graphics/patterns/pat555.zfs"},
ArchiveDescriptor{relative_path:"ctp_data/default/graphics/patterns/pat565.zfs"},
ArchiveDescriptor{relative_path:"ctp_data/default/graphics/pictures/pic555.zfs"},
ArchiveDescriptor{relative_path:"ctp_data/default/graphics/pictures/pic565.zfs"},
ArchiveDescriptor{relative_path:"ctp_data/default/sound/sound.zfs"},
ArchiveDescriptor{relative_path:"ctp_data/english/gamedata/gl/gl.zfs"},
ArchiveDescriptor{relative_path:"ctp_data/english/graphics/patterns/pat555.zfs"},
ArchiveDescriptor{relative_path:"ctp_data/english/graphics/patterns/pat565.zfs"},
ArchiveDescriptor{relative_path:"ctp_data/english/graphics/pictures/pic555.zfs"},
ArchiveDescriptor{relative_path:"ctp_data/english/graphics/pictures/pic565.zfs"},
ArchiveDescriptor{relative_path:"ctp_data/english/sound/sound.zfs"}];
/// Released CTP2 source archive locations; source bytes are never modified.
const CTP2:[ArchiveDescriptor;10_usize]=[
ArchiveDescriptor{relative_path:"ctp2_data/default/graphics/patterns/pat555.zfs"},
ArchiveDescriptor{relative_path:"ctp2_data/default/graphics/patterns/pat565.zfs"},
ArchiveDescriptor{relative_path:"ctp2_data/default/graphics/pictures/pic555.zfs"},
ArchiveDescriptor{relative_path:"ctp2_data/default/graphics/pictures/pic565.zfs"},
ArchiveDescriptor{relative_path:"ctp2_data/default/sound/sound.zfs"},
ArchiveDescriptor{relative_path:"ctp2_data/english/graphics/patterns/pat555.zfs"},
ArchiveDescriptor{relative_path:"ctp2_data/english/graphics/patterns/pat565.zfs"},
ArchiveDescriptor{relative_path:"ctp2_data/english/graphics/pictures/pic555.zfs"},
ArchiveDescriptor{relative_path:"ctp2_data/english/graphics/pictures/pic565.zfs"},
ArchiveDescriptor{relative_path:"ctp2_data/english/sound/sound.zfs"}];
/// Preserves the complete prior supported inventory/order.
pub(super) const fn required(version:GameVersion)->&'static[ArchiveDescriptor] {match version {GameVersion::CTP1=>&CTP1,GameVersion::CTP2=>&CTP2}}
