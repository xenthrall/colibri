use crate::model::project::{Project, TrackId};
use crate::{Error, Result};

pub fn reorder(project: &mut Project, track: TrackId, index: usize) -> Result<()> {
    let from = project
        .tracks
        .iter()
        .position(|other| other.id == track)
        .ok_or(Error::UnknownTrack)?;
    let moved = project.tracks.remove(from);
    let index = index.min(project.tracks.len());
    project.tracks.insert(index, moved);
    Ok(())
}
