---
created: 2026-12-28
updated: 2026-12-28
type: task
status: open
priority: high
---

# Verify AAX plugins inside Pro Tools

## Description

The AAX code passes Avid's validator, but no Avid host has played sound through a SYRUP plugin. Avid's DAE engine did not list our unsigned bundle.

Check in Pro Tools Developer: live sound, bypass, automation, sidechain, session save and reload, the editor window and its scaling, the gain-reduction meter, control surface pages, AudioSuite with the live processor, and an `OfflineAudioProcessor` with analysis and a longer result. Check VoiceOver on a Mac. Sign one bundle with the real `wraptool`; so far only a stand-in program was called.

The Pro Tools Developer 2026.4 installer is downloaded but not installed. It needs an iLok authorization from Avid.

## Design questions

None: this only checks what is already built.

## Comments

### 2026-12-29T02:01:13Z · @claude

Waiting for a Pro Tools Developer licence. The program does not start without one.

### 2026-12-29T02:39:57Z · @claude

The owner has to activate the Pro Tools Developer licence before this check can run.
