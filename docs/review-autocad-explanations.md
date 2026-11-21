# AutoCAD LT explanations - review list

Rewritten by Sonnet 5.5 from Autodesk's official help pages (and AutoCAD LT 2027's own tooltips where there's no page), then checked by Hermes. Cost $0.15.
Tick **Approve** (or write a correction under it). Approved items become `reviewed` and are never overwritten.

## Needs a look (22) - each has a note under Check

### APPSTORE (your alias: -) - Open the Autodesk App Store
- **Says:** Opens the Autodesk App Store website, where you can browse and download free or paid add-ons that extend the program.
- **Then:** Your web browser opens the App Store site. → Browse or search for an add-on. → Download it from the website.
- **Tip:** This command used to be called EXCHANGE.
- **Kind / topic:** command / Panels & help · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-Core/files/GUID-51D7FD80-6761-44CA-99B1-61EC5F5F8218.htm))
- **Check:** doc is the general AutoCAD 2026 page, not an LT page; confirm it works in LT 2027
- [ ] Approve

### BASE (your alias: BA) - Set the drawing's insertion point
- **Says:** Sets the point that is used to anchor this drawing when you insert it into another drawing or attach it as a reference.
- **Then:** Click a point in the drawing, or type its coordinates.
- **Tip:** The point is saved as coordinates in the current UCS (your current drawing grid).
- **Kind / topic:** command / Files & saving · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT/files/GUID-C44D8156-1A45-43A4-B0DC-65DB48371381.htm))
- **Check:** doc does not list the prompt text; the step is inferred from the description
- [ ] Approve

### BLIPMODE (your alias: BM) - Click marks (not in AutoCAD LT)
- **Says:** Used to show tiny + marks where you click. AutoCAD LT no longer has this command, so typing it does nothing.
- **Tip:** Seeing stray + marks anyway? Zoom in or out once and they disappear.
- **Kind / topic:** obsolete / Drawing helpers · **Based on:** docs ([source](https://help.autodesk.com.s3.amazonaws.com/sfdcarticles/Unable-to-use-the-blipmode-command-in-AutoCAD-LT))
- **Check:** Autodesk support: LT answers 'Unknown command BLIPMODE'. Your acadlt.pgp alias BM points to it; consider removing the alias.
- [ ] Approve

### CUILOAD (your alias: MENULOAD) - Load a customization file
- **Says:** Opens a window where you can find and load a CUIx file, which adds custom menus, toolbars and settings.
- **Then:** The Load/Unload Customizations window opens. → Find your CUIx file and load it.
- **Tip:** If FILEDIA is 0, you type the file's path at the command line instead of using a window.
- **Kind / topic:** command / Other · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT/files/GUID-B5969D87-7FE8-47B4-A02F-38E7897A6CB4.htm))
- **Check:** alias MENULOAD in pgp; doc says old MNS/MNU/CUI files were replaced by CUIx
- [ ] Approve

### CUIUNLOAD (your alias: MENUUNLOAD) - Unload a customization file
- **Says:** Opens a window where you can unload a CUIx file so its custom menus and toolbars are removed.
- **Then:** The Load/Unload Customizations window opens. → Select the loaded file and unload it.
- **Tip:** It opens the same window as CUILOAD; only the typed prompts differ when FILEDIA is 0.
- **Kind / topic:** command / Other · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT/files/GUID-23680536-A347-424E-A583-A9EA40EC9503.htm))
- **Check:** alias MENUUNLOAD in pgp
- [ ] Approve

### ETRANSMIT (your alias: -) - Package files to send
- **Says:** Bundles drawings together with the files they depend on, like references and fonts, into one package ready to send by internet.
- **Then:** The Create Transmittal window opens. → Choose the drawing files to include. → Create the package.
- **Tip:** Related files such as xrefs and fonts are added automatically. Type -ETRANSMIT for the command-line version.
- **Kind / topic:** command / Files & saving · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT/files/GUID-413A58AD-C86F-432F-A4AC-A2737237001A.htm))
- **Check:** doc gives no step-by-step prompts for the dialog; steps are general
- [ ] Approve

### GEOMETRYCLEANUPCLOSE (your alias: GCCLOSE) - Close the Geometry Cleanup panel
- **Says:** Closes the Geometry Cleanup panel, a tool that scans your drawing for common geometry errors and helps fix them.
- **Tip:** The same panel is opened by the matching open command (GCOPEN).
- **Kind / topic:** panel / Panels & help · **Based on:** tooltip (AutoCAD LT 2027 program tooltip)
- **Check:** old draft was wrong: this closes the palette, it does not close gaps. Alias GCCLOSE per user pgp.
- [ ] Approve

### GEOMETRYCLEANUPOPEN (your alias: GCOPEN) - Open the Geometry Cleanup panel
- **Says:** Opens the Geometry Cleanup panel, a tool that scans your drawing for common geometry errors and helps you fix them.
- **Tip:** Use the matching close command (GCCLOSE) to hide the panel again.
- **Kind / topic:** panel / Panels & help · **Based on:** tooltip (AutoCAD LT 2027 program tooltip)
- **Check:** old draft was wrong: this opens the palette, it does not break geometry. Alias GCOPEN per user pgp.
- [ ] Approve

### GEOMETRYERRORREVIEWCLOSE (your alias: GCRCLOSE) - Close the geometry error review
- **Says:** Closes the review window that lists geometry errors found by Geometry Cleanup in your drawing.
- **Kind / topic:** panel / Panels & help · **Based on:** guess
- **Check:** no official page; inferred from the name and the Geometry Cleanup feature. Old draft said '3D shapes', which is unconfirmed. Alias GCRCLOSE.
- [ ] Approve

### HELIX (your alias: -) - Draw a spiral or spring
- **Says:** Draws a flat spiral or a 3D spring shape, handy as a path for making springs, threads, or round stairs.
- **Then:** Click the center of the base → Type the base radius and press Enter → Type the top radius, or press Enter to keep the same → Type the height and press Enter
- **Tip:** Defaults to 3 turns, with a maximum of 500. Options let you set turns, turn height, and twist direction.
- **Kind / topic:** command / Drawing · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-Core/files/GUID-C6FE985E-8978-4D11-8490-D81CFB323CDD.htm))
- **Check:** AutoCAD LT help has no HELIX page (doc is from full AutoCAD). Type HELIX once in LT 2027 to confirm it exists.
- [ ] Approve

### LIMITS (your alias: LM) - Set the drawing boundary
- **Says:** Sets an invisible rectangle that can limit where the grid shows and where you can click or type points.
- **Then:** Enter the lower-left corner → Enter the upper-right corner → Or type On or Off to turn limits checking on or off
- **Tip:** With limits checking on, you can't pick points outside the boundary, though parts of objects like circles can still extend past it.
- **Kind / topic:** command / Drawing helpers · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT/files/GUID-6CF82FC7-E1BC-4A8C-A23D-4396E3D99632.htm))
- **Check:** alias LM per user pgp
- [ ] Approve

### MASSPROP (your alias: -) - Measure area and mass properties
- **Says:** Calculates measurements like area, perimeter, and center point for flat regions, or volume and mass for 3D solids.
- **Then:** Select the 2D regions or 3D solids → Read the results shown in the text window
- **Tip:** It only works on regions and 3D solids, not ordinary lines. For solids, density is always treated as 1.
- **Kind / topic:** command / Measuring & notes · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT/files/GUID-CAA51229-293E-4A0C-BFF3-93226252CF13.htm))
- **Check:** doc text was truncated; solid properties like volume are not fully confirmed from the supplied text
- [ ] Approve

### MEASUREMENT (your alias: -) - Switch imperial or metric patterns
- **Says:** Chooses whether the drawing uses imperial or metric hatch patterns (fill designs) and linetype files (dashed and dotted line styles).
- **Then:** Type 0 to use the imperial pattern and linetype files → Type 1 to use the metric pattern and linetype files
- **Tip:** It starts at 0 or 1 depending on your template, and it is saved with the drawing. It does not change your drawing units.
- **Kind / topic:** setting / Other · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT/files/GUID-1D074C55-0B63-482E-8A37-A52AC0C7C8FE.htm))
- **Check:** Old draft was wrong: it said inches or millimeters, but the variable only picks hatch pattern and linetype files.
- [ ] Approve

### MTPROP (your alias: MTEDIT) - Edit a text note
- **Says:** Lets you change the wording or formatting of an existing multiline text note (several lines of text in one block).
- **Then:** Select the multiline text you want to change → Edit it in the ribbon tab or in-place text editor that appears → Close the editor to apply your changes
- **Tip:** Depending on your setup, you get either the multiline text tab on the ribbon or the in-place text editor.
- **Kind / topic:** command / Measuring & notes · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT/files/GUID-435E2E51-D38D-4717-91F2-8229F32676B6.htm))
- **Check:** The context is the MTEDIT page, found by searching for MTPROP. There is no official MTPROP page, so please check what MTPROP does. Old draft (a properties dialog) was unsupported.
- [ ] Approve

### PKFSTGROUP (your alias: -) - Open the group manager
- **Says:** Opens the old Group Manager, where you combine drawing objects into groups so you can work on them as one unit.
- **Then:** Click Create Group and type a name → Select the objects to put in the group → Use the Selectable light bulb to choose whether clicking one object picks the whole group
- **Tip:** Group names can be up to 31 characters and can't contain spaces.
- **Kind / topic:** panel / Layers & groups · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT/files/GUID-95862325-4BC5-4984-9CF6-C6A9F030ADB5.htm))
- **Check:** Old draft was wrong: this is a command that opens the legacy Group Manager, not a 0/1 setting.
- [ ] Approve

### PUSHTOFORMAOPEN (your alias: P2F) - Open the Forma upload panel
- **Says:** Opens a panel for uploading your drawing's layouts as PDFs to Forma Data Management, a cloud storage service.
- **Then:** All layouts are ticked by default, so untick the ones you don't want → Edit the PDF file names if needed → Click Select Folder, then choose a project and folder → Click OK to create and upload the PDFs
- **Tip:** Uploads run in the background, so the PDFs may not show up in the cloud right away.
- **Kind / topic:** panel / Files & saving · **Based on:** tooltip (AutoCAD LT 2027 program tooltip)
- **Check:** Steps come from the older Autodesk Docs page (PUSHTODOCSOPEN), and the Forma wording may differ. Old draft wrongly said it sends the model.
- [ ] Approve

### REINIT (your alias: RI) - Reload device and settings files
- **Says:** Reloads the digitizer (a pen-and-tablet input device), its port, and the program parameters file.
- **Then:** Type REINIT and press Enter → In the Re-initialization dialog, choose what to reload → Click OK
- **Tip:** Mostly useful for digitizer users. The dialog is where you pick what to reload.
- **Kind / topic:** command / Other · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT/files/GUID-F68C58E5-9C43-447B-85F0-3918CC346DA0.htm))
- **Check:** Old draft was wrong: it mentioned plotters and display, but the doc only lists the digitizer, its port and the program parameters file.
- [ ] Approve

### REVCLOUD (your alias: RC) - Draw a revision cloud
- **Says:** Draws a bumpy cloud outline around parts of a drawing that are being reviewed or changed, so they stand out.
- **Then:** Pick one corner, then the opposite corner, for a rectangular cloud. → Or choose Polygonal or Freehand to draw a different shape. → Or choose Object to turn a circle or closed polyline into a cloud. → Use Modify to redraw part of an existing cloud.
- **Tip:** The first cloud in a drawing sets its arc size from your current view. Use Arc Length to change it.
- **Kind / topic:** command / Measuring & notes · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT/files/GUID-7BC6D4B1-5279-4B5F-90E0-AC87DA861E78.htm))
- **Check:** Old draft steps ('Press Enter to close it') were not in the doc and were replaced with the real options.
- [ ] Approve

### REVDATE (your alias: RD, REV) - Stamp the date and user
- **Says:** Adds a small stamp showing your user name, the current date and time, and the drawing name, or refreshes an existing stamp.
- **Then:** Type REVDATE and press Enter. → A stamp block is inserted, or the existing one is updated.
- **Tip:** You can explode the stamp and move its contents elsewhere, such as into a title block.
- **Kind / topic:** command / Measuring & notes · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT/files/GUID-DFBFDA70-BCAA-45E7-BA28-26F8F6344708.htm))
- **Check:** Old draft was wrong: the doc describes no picking or typing of a date. The stamp uses the current time and user.
- [ ] Approve

### SPLINEDIT (your alias: SPE) - Edit a smooth curve
- **Says:** Changes an existing smooth curve (spline), for example by closing it, joining it to other curves, or adjusting its points.
- **Then:** Pick the spline you want to change. → Choose an option such as Close/Open, Join, or Fit Data. → Follow the prompts for that option. → Press Enter to finish.
- **Tip:** Switching from control vertices to fit points makes the curve degree 3, so a higher-degree curve may change shape.
- **Kind / topic:** command / Changing shapes · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT/files/GUID-5530922C-6828-48B1-804C-EDD9053535BD.htm))
- **Check:** Doc text was cut off, so not every sub-option is covered.
- [ ] Approve

### VPLAYER (your alias: VL) - Hide layers in one view
- **Says:** Freezes or thaws layers in selected layout viewports, so you can hide things in one view without affecting the others.
- **Then:** Choose an option such as Freeze or Thaw. → Type the layer names. → Choose which viewports it applies to: All, Select, Current, or Except Current.
- **Tip:** On the Model tab only Newfrz and Vpvisdflt work. Newfrz makes new layers frozen in all viewports.
- **Kind / topic:** command / Layers & groups · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT/files/GUID-EB4DA3DA-5466-4D48-9AEC-6828B82BDEF9.htm))
- **Check:** Old draft mentioned On/Off, which the doc does not list. Replaced with Freeze/Thaw and the other real options.
- [ ] Approve

### WMFOUT (your alias: WO) - Save as a WMF picture
- **Says:** Saves objects from your drawing into a Windows Metafile (WMF, a Windows picture file) that other programs can open.
- **Then:** Type WMFOUT and press Enter. → Name the file in the Create WMF window and save. → Select the objects to include, then press Enter.
- **Kind / topic:** command / Files & saving · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT/files/GUID-6B7ECC84-F2D5-402C-8719-E8FE2171AE96.htm))
- **Check:** The doc is very short and does not mention choosing objects; the prompt for that is likely but unconfirmed.
- [ ] Approve

## Checked against the docs, no issues found (12)

### AUNITS (your alias: -) - Choose how angles are shown
- **Says:** Sets the style used to display angles, such as plain degrees or radians, in the current drawing.
- **Then:** Type 0 for decimal degrees (normal) → Type 1 for degrees/minutes/seconds, 2 for gradians → Type 3 for radians, 4 for surveyor's units
- **Tip:** Default is 0 (decimal degrees). The setting is saved with the drawing.
- **Kind / topic:** setting / Measuring & notes · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT/files/GUID-C7C0F6A5-7982-43DB-97F9-5B9B0044E9FA.htm))
- [ ] Approve

### BLOCKICON (your alias: BUPDATE) - Refresh block preview pictures
- **Says:** Creates the small preview images that DesignCenter shows for blocks made in an older version of the program.
- **Then:** Type block names separated by commas; wildcards like ? work. → Press Enter and wait for the status message. → Press Esc to stop early.
- **Tip:** Example: typing b1,?2 updates block B1 and every two-letter block name ending in 2.
- **Kind / topic:** command / Other · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT/files/GUID-144172C9-FCC6-4326-B69B-39E269DF1F25.htm))
- [ ] Approve

### COUNT (your alias: -) - Count matching objects
- **Says:** Counts how many copies of an object or block are in your drawing and highlights each one so you can check.
- **Then:** Select the object or block you want to count. → Choose the area: click two corners, or pick Entire Model Space, Object, or Polygonal. → Read the result in the Count toolbar at the top.
- **Tip:** While counting, every match is highlighted and a Count toolbar appears at the top of the drawing.
- **Kind / topic:** command / Measuring & notes · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT/files/GUID-3A0C3460-6ABC-4D13-BF1F-D2BFCD399851.htm))
- [ ] Approve

### FACETRES (your alias: -) - Set smoothness of shaded curves
- **Says:** Sets how smooth curved 3D objects look when shaded, rendered, or drawn with hidden lines removed. Higher values look smoother.
- **Then:** Type a number from 0.01 to 10 → Higher numbers give smoother curves → Lower numbers give a rougher, faster look
- **Tip:** Default is 0.5, saved in the drawing. In AutoCAD LT it only helps display 3D objects made in other programs.
- **Kind / topic:** setting / Other · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT/files/GUID-2DF46705-EE9E-409F-86B5-ED391CE207DC.htm))
- [ ] Approve

### ID (your alias: -) - Show a point's coordinates
- **Says:** Shows the exact X, Y, Z position of a spot you click, so you know precisely where it is.
- **Then:** Click the point you want to check → Read the X, Y, Z values at the command line
- **Tip:** The point is remembered as the last point. Type @ at the next point prompt to reuse it.
- **Kind / topic:** command / Measuring & notes · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT/files/GUID-F258AC00-5E9F-4B6B-A670-33F7708E3FB6.htm))
- [ ] Approve

### ISOLINES (your alias: -) - Set contour lines on curved solids
- **Says:** Sets how many contour lines show on the curved surfaces of 3D solids. More lines make curves easier to read.
- **Then:** Type a number from 0 to 2047 → Press Enter
- **Tip:** Default is 4, saved in the drawing.
- **Kind / topic:** setting / Other · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT/files/GUID-64DC6A85-C9FA-4808-83AD-7F0705296A65.htm))
- [ ] Approve

### OOPS (your alias: OO) - Bring back erased objects
- **Says:** Restores the objects you deleted with the last ERASE command, so you can undo an accidental delete.
- **Then:** Type OOPS and press Enter
- **Tip:** It also works after BLOCK or WBLOCK, but it can't restore objects on a layer removed with PURGE.
- **Kind / topic:** command / Undo, copy & paste · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT/files/GUID-0E72CDCD-9ECA-453A-8A04-CA2921740270.htm))
- [ ] Approve

### PICKADD (your alias: -) - Choose how picks add to selection
- **Says:** Controls whether each new click replaces what you have selected or gets added to it.
- **Then:** Type 0 or 3 so each new pick replaces the old selection → Type 1 to add each pick to the selection → Type 2 to add each pick and keep things selected after SELECT ends (default)
- **Tip:** The default is 2. Holding Shift while you pick adds or removes objects whatever the setting.
- **Kind / topic:** setting / Picking things · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT/files/GUID-47C2A568-30EE-4F07-916F-884CDE25CBCA.htm))
- [ ] Approve

### PUSHTOFORMACLOSE (your alias: P2FCLOSE) - Close the Forma upload panel
- **Says:** Closes the Push to Forma Data Management panel, which is used to upload your layouts as PDFs.
- **Tip:** Forma Data Management was formerly called Autodesk Docs.
- **Kind / topic:** panel / Panels & help · **Based on:** tooltip (AutoCAD LT 2027 program tooltip)
- [ ] Approve

### QTEXT (your alias: QT) - Show text as simple boxes
- **Says:** Shows text as plain boxes instead of letters, so drawings with lots of text redraw faster.
- **Then:** Type QTEXT and press Enter → Choose whether to turn it on or off → Type REGEN to see the change on text already in the drawing
- **Tip:** Existing text only changes after REGEN. It affects how text is displayed and plotted.
- **Kind / topic:** command / Looking around · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT/files/GUID-DFBE6C48-893B-4CE1-9B28-0656FABFAAB7.htm))
- [ ] Approve

### WMFIN (your alias: WI) - Bring in a WMF picture
- **Says:** Imports a Windows Metafile (WMF, a Windows picture file) into your drawing as a single block.
- **Then:** Type WMFIN and press Enter. → Choose the WMF file in the window that opens. → Pick the insertion point (where it goes). → Optionally set scale or rotation.
- **Tip:** Only the line-drawing (vector) part of a WMF is imported. It resizes and prints without losing sharpness.
- **Kind / topic:** command / Files & saving · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT/files/GUID-EAC08DDA-5D62-4A2A-8A84-37F20779941A.htm))
- [ ] Approve

### WORKSPACE (your alias: -) - Switch workspace layout
- **Says:** Switches, saves, or manages workspaces, which are saved arrangements of toolbars and panels on your screen.
- **Then:** Type WORKSPACE and press Enter. → Choose Set Current to switch to a saved workspace. → Or choose Save As, Edit, Rename, Delete, or Settings to manage them. → Type ? to list all workspaces.
- **Tip:** You can also switch workspaces with the Workspace Switching button on the status bar.
- **Kind / topic:** command / Panels & help · **Based on:** docs ([source](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT/files/GUID-8B5DFCAD-7CE6-4C57-9CA3-5243E54D5EB1.htm))
- [ ] Approve
