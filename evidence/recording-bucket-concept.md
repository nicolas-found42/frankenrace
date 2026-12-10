# A shared library for Frankenrace recordings

A private Hugging Face Storage Bucket could give each Frankenrace recording a shared home. A small web viewer would give each run a link. Someone reviewing a result could open the same recording as the person who captured it, even after the original machine has cleared its local copy.

## Finding and viewing a run

Imagine looking for the Skyline’s 402 m launch on the flat pad. You could find it by car, scenario, or track, then open a page showing the run summary, duration, and peak speed. The storyboard would give you a quick visual read. You could play the video to see the launch in motion, or open a frame from the event timeline when the run has a flagged event.

The viewer would load each artifact on demand. Reading a summary would take only the report and the images you open. If a result deserved a closer look, the same page would offer the raw telemetry and the complete recording folder for local analysis.

## What lives in the bucket

Each archived run would keep its original folder structure, including the session metadata, report, and whatever video, frames, and telemetry it contains. That keeps the report’s relative links meaningful when someone downloads the folder. A small index would let the viewer list available runs by date, car, track, and scenario without opening each recording.

The lab can change how it selects and transfers recordings while reviewers keep using the same links to archived runs.
