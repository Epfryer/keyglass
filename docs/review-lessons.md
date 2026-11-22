# Lessons to review

Lessons that failed the automatic check are hidden in the app. Fix one by editing packs/lessons/<app>.json and setting "status": "reviewed" (kept on re-runs).

## autocad: 10 shown, 2 hidden

- **Label rooms and features** (text > mtext > leader): The leader step says to connect a note, but the leader explanation only supports attaching annotation created through its own Annotation options (Mtext creates a new note). It doesn't explain how to c
- **Attach a reference drawing** (xattach > xref > xclip): The xclip step omits selecting the external reference first, which the xclip explanation requires before choosing a boundary. The lesson has no step for that selection, so the crop can't be done as wr

## rhino: 12 shown, 1 hidden

- **Organize and hide objects** (selwindow > group > hide > show): The hide step says "Hide the selected group", but the group command's explanation doesn't say the group stays selected, and the hide explanation requires selecting the objects. The lesson needs a step

## photoshop: 11 shown, 1 hidden

- **Make a photo collage** (marquee tools > layer via copy > free transform > move tool > group layers > save as): The goal promises a collage from copied parts (plural), but the steps copy only one selection into one layer. The group step needs multiple layers, and the lesson has no step to repeat the select, cop
