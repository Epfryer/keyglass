# Photoshop explanations - review list

Written from Photoshop (Adobe help, archived Oct 2025) by GPT-5.6 Luna, fact-checked by Claude Haiku 5.5. 22 passed, 21 flagged.
Tick **Approve** or write a correction under it. Re-run: `python tools/doc_author.py --app photoshop`.

## 1. Needs a look (21)

- **brush tools**: Use brush tools — Paint, repair imperfections, blend colors, or reproduce pixels and selected history states with different brush tools.
  - Then: Press B to access the Brush, Pencil, Color Replacement, or Mixer Brush tool. → Press J to access the Spot Healing Brush or Healing Brush tool. → Press Y to access the History Brush or Art History Brush tool.
  - Tip: Hold ~ to toggle between painting and erasing with the same brush.
  - Check: This entry combines several brush tools and shortcuts.
  - Source: https://helpx.adobe.com/photoshop/using/tools.html
  - [ ] Approve

- **clone stamp tools**: Copy with stamp tools — Paint with pixels from another image area or a selected pattern to copy image content.
  - Then: Press S to access the Clone Stamp or Pattern Stamp tool. → Use the Clone Stamp tool to paint with a sample of an image.
  - Tip: Press S to access both stamp tools.
  - Check: This entry combines the Clone Stamp and Pattern Stamp tools.
  - Source: https://helpx.adobe.com/photoshop/using/tools.html
  - [ ] Approve

- **crop tools**: Trim an image — Trim an image with the Crop tool.
  - Then: Press C to access the Crop, Perspective Crop, Slice, or Slice Select tool. → Use the Crop tool to trim images. → Press Enter on Windows or Return on macOS to accept cropping. → Press Esc to exit cropping.
  - Tip: Press / to toggle the crop shield off and on.
  - Check: This entry combines several tools and crop-related shortcuts.
  - Source: https://helpx.adobe.com/photoshop/using/tools.html
  - [ ] Approve

- **curves**: Adjust tone with Curves — Adjust the tonality of your composite to change its color and brightness.
  - Then: Open the Curves dialog box. → Select points with Shift-click. → Move a selected point with the arrow keys. → Delete a selected point with Delete.
  - Tip: Control-click or Command-click the image to set a point on the composite curve.
  - Check: Checker: Plain text says Curves changes color; source only says it adjusts tonality of the composite.
  - Source: https://helpx.adobe.com/photoshop/using/tools.html
  - [ ] Approve

- **decrease brush size**: Decrease brush size — Make the brush smaller for more precise painting or editing.
  - Then: Press [. → The brush size decreases.
  - Tip: In Camera Raw, use [ or ] to decrease or increase brush size.
  - Check: Checker: Plain text's rationale 'for more precise painting or editing' is not stated in the source.
  - Source: https://helpx.adobe.com/photoshop/using/tools.html
  - [ ] Approve

- **dodge / burn / sponge**: Adjust image exposure — Use Dodge and Burn to adjust exposure in image areas.
  - Then: Press O to use the Dodge, Burn, or Sponge tool.
  - Tip: Use Shift+Alt+S/M/H on Windows, or Shift+Option+S/M/H on macOS, for shadows, midtones, or highlights.
  - Check: The documentation gives no further Sponge tool behavior.
  - Source: https://helpx.adobe.com/photoshop/using/tools.html
  - [ ] Approve

- **fit on screen**: Fit the view or layer — Fit a layer to the screen, or switch the view to Fit Screen or 100%.
  - Then: Alt-click a layer on Windows, or Option-click a layer on macOS, to fit layer(s) to screen. → On macOS, press Command+0 for Fit Screen. → On macOS, press Command+1 for 100%.
  - Tip: The documentation lists the Fit Screen and 100% shortcuts only for macOS.
  - Check: No Windows shortcut is provided for Fit Screen or 100%.; Checker: Source lists Command+0 and Command+1 together without assigning Fit Screen to 0 and 100% to 1.
  - Source: https://helpx.adobe.com/photoshop/using/tools.html
  - [ ] Approve

- **free transform**: Transform freely — Open Free Transform using its keyboard shortcut.
  - Tip: Press Control+T on Windows or Command+T on macOS.
  - Check: The supplied text gives only the shortcut, not what Free Transform changes.
  - Source: https://helpx.adobe.com/photoshop/using/tools.html
  - [ ] Approve

- **healing brush tools**: Repair imperfections — Use healing tools to remove blemishes or repair image imperfections.
  - Tip: Press J to select the Spot Healing Brush, Healing Brush, Patch, or Red Eye tool.
  - Check: The supplied shortcut groups several tools, so it does not identify one specific tool.
  - Source: https://helpx.adobe.com/photoshop/using/tools.html
  - [ ] Approve

- **hue/saturation**: Adjust hue and saturation — Adjust hue and saturation in an image.
  - Check: The documentation provides no steps or explanation beyond the command name.
  - Source: https://helpx.adobe.com/photoshop/using/tools.html
  - [ ] Approve

- **increase brush size**: Increase brush size — Increase the brush size for painting.
  - Tip: Press ] to increase brush size.
  - Check: The documentation lists this shortcut in several contexts but gives no general command steps.
  - Source: https://helpx.adobe.com/photoshop/using/tools.html
  - [ ] Approve

- **inverse selection**: Invert a selection — Apply Inverse Selection to the current selection.
  - Tip: Press Shift+F7 to use Inverse Selection.
  - Check: The documentation provides only the command name and shortcut.
  - Source: https://helpx.adobe.com/photoshop/using/tools.html
  - [ ] Approve

- **invert**: Invert a layer mask — Invert a layer mask when using Select and Mask.
  - Tip: In Select and Mask, use Control+I on Windows or Command+I on macOS.
  - Check: The source lists three different Invert shortcuts and uses.
  - Source: https://helpx.adobe.com/photoshop/using/tools.html
  - [ ] Approve

- **layer via copy**: Create a layer by copying — Create a new layer via copying or cutting.
  - Tip: Use Control+J or Command+J for a new layer via copy.
  - Check: The source includes both New layer via copy and New layer via cut.
  - Source: https://helpx.adobe.com/photoshop/using/tools.html
  - [ ] Approve

- **levels**: Adjust tone with Levels — Adjust color and tone with Levels and Curves eyedroppers.
  - Then: Use the Levels or Curves eyedroppers.
  - Check: The source provides only a tools-page heading, not detailed steps.
  - Source: https://helpx.adobe.com/photoshop/using/tools.html
  - [ ] Approve

- **merge down**: Copy a layer downward — Copy the current layer to the layer below it.
  - Then: Open the Layers panel pop-up menu. → Choose Merge Down while holding Alt on Windows or Option on macOS.
  - Tip: The command is in the Layers panel pop-up menu.
  - Check: The source describes this as copying the current layer to the layer below, although the command is named Merge Down.
  - Source: https://helpx.adobe.com/photoshop/using/tools.html
  - [ ] Approve

- **save**: Save your Photoshop file — Save your files in Photoshop so your work is stored.
  - Check: The supplied text lists saving topics but gives no save steps or details.
  - Source: https://helpx.adobe.com/photoshop/using/tools.html
  - [ ] Approve

- **save as**: Save a file another way — Save files in Photoshop or another graphics format when you need to store or export them.
  - Check: The supplied text lists saving topics but gives no Save As steps or details.
  - Source: https://helpx.adobe.com/photoshop/using/tools.html
  - [ ] Approve

- **select all**: Select all pins or layers — Select all pins or layers at once in the documented Photoshop contexts.
  - Tip: In Puppet Warp, press Control+A on Windows or Command+A on macOS to select all pins.
  - Check: The supplied text documents Select All only for Puppet Warp pins and all layers, not as a general command.
  - Source: https://helpx.adobe.com/photoshop/using/tools.html
  - [ ] Approve

- **zoom in**: Zoom in — Magnify the image view to inspect details more closely.
  - Then: Switch to the Zoom In tool with Control+Spacebar (Windows) or Command+Spacebar (macOS). → Click in the image to zoom in.
  - Tip: In Camera Raw, press Ctrl/Command + + to zoom in.
  - Check: The documentation describes Zoom In as a tool switch, not a standalone typed command.
  - Source: https://helpx.adobe.com/photoshop/using/tools.html
  - [ ] Approve

- **zoom out**: Zoom out — Reduce the image view so you can see more of it at once.
  - Then: Switch to the Zoom Out tool with Alt+Spacebar (Windows) or Option+Spacebar (macOS). → Click in the image to zoom out.
  - Tip: In Camera Raw, press Ctrl/Command + - to zoom out.
  - Check: The documentation describes Zoom Out as a tool switch, not a standalone typed command.
  - Source: https://helpx.adobe.com/photoshop/using/tools.html
  - [ ] Approve

## 2. Passed (22)

- **100% zoom**: View at 100% — View an image at 100% magnification to see its actual size.
- **default colors**: Set default colors — Set the default foreground and background colors for Photoshop tools.
- **deselect**: Deselect selections — Remove the current selection so selected areas are no longer active.
- **eraser tools**: Erase image areas — Erase pixels, restore a previously saved state, or make areas transparent.
- **eyedropper tools**: Sample an image color — Sample colors in an image to adjust color and tone.
- **group layers**: Group layers — Group layers so you can manage them as a group.
- **hand tool**: Move an image — Move an image within its window while viewing it.
- **history brush tools**: Paint with history brushes — Paint a copy of a selected state or snapshot into the current image window, using regular or stylized strokes.
- **lasso tools**: Select with lasso tools — Make freehand, straight-line, or edge-following selections as you drag.
- **marquee tools**: Make a marquee selection — Make rectangular, elliptical, horizontal, or vertical selections with marquee tools.
- **move tool**: Move a selection or layer — Move a selection or layer to reposition it.
- **new layer**: Create a new layer — Create a new layer in the Layers panel.
- **object/quick selection, magic wand**: Select image areas — Use Object Selection, Quick Selection, or Magic Wand to select specific areas of an image.
- **path / direct selection**: Select paths or segments — Use Path Selection or Direct Selection to select shapes or segments with anchor points and direction lines.
- **pen tools**: Draw smooth paths — Use the Pen tools to draw smooth-edged paths.
- **quick mask**: Switch Quick Mask modes — Switch between Standard and Quick Mask modes to create a temporary quick mask.
- **rotate view**: Rotate the canvas view — Rotate the canvas without permanently changing the image, so you can view it from another angle.
- **shape tools**: Draw shapes and lines — Draw shapes and lines on a normal layer or shape layer, including custom shapes chosen from a list.
- **toggle last state**: Toggle a layer lock — Toggle transparency locking for the target layer, or apply the last lock you used.
- **type tools**: Create type — Create type on an image, or create a selection shaped like type.
- **undo**: Undo the last command — Undo the last command so you can reverse your most recent change.
- **zoom tool**: Zoom the image — Magnify or reduce the image view to inspect details or see more of the image.

## 3. No official page (4)
cycle screen modes, gradient / paint bucket, stamp visible, swap colors