# Changelog
All notable changes to this project will be documented in this file.
Format based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [0.3.0]

### Fixed
- Exported files with controller values or overlapping events were not correct MIDI. Delta times are now written for every message, and notes are interleaved by time.
- Silence wrote three zero bytes into the track.
- A cut-off or damaged file could panic the importer. It is now an error, as is a note left on.
- Controller values were dropped on import.
- Very large ticks, a zero `ticks_per_beat` and large octaves could panic.

### Changed
- Files written by 0.2.0 or earlier with controller values or Silence are still read. Where events overlapped, those files recorded the later one at the wrong time, and that cannot be recovered.
- The importer now refuses files with more than one track or SMPTE timing.
- `analyze` and `avg_tension` sample at most `MAX_ANALYSIS_BEATS` beats. Ties for the dominant speech act go to the lowest note.

### Added
- `try_to_midi_bytes`, `try_conversation_to_midi`, `MAX_ANALYSIS_BEATS`.

## [0.2.0] - 2026-06-08
### Added
- Production maturity: CI pipeline, doc comments, examples

## [0.1.0] - 2026-06-07
### Added
- Initial release
