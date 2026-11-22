# Rhino explanations - review list

Written from Rhino 8 (docs.mcneel.com) by GPT-5.6 Luna, fact-checked by Claude Haiku 5.5. 100 passed, 10 flagged.
Tick **Approve** or write a correction under it. Re-run: `python tools/doc_author.py --app rhino`.

## 1. Needs a look (10)

- **arrowhead**: Add an arrowhead — Change one end of a curve into an arrowhead for marking direction.
  - Then: Pick the curve near the end where you want the arrowhead.
  - Tip: This command is not on a toolbar or menu.
  - Check: Checker: 'for marking direction' is an added purpose not stated in the source.
  - Source: https://docs.mcneel.com/rhino/8/help/en-us/commands/leader.htm#Arrowhead
  - [ ] Approve

- **copytoclipboard paste invert hide**: Paste objects — Inserts objects from the Clipboard into your model.
  - Then: Paste Rhino objects from the Clipboard. → Restore their properties and location. → Create their original layer if it does not exist.
  - Tip: Right-click the Paste toolbar button to paste objects on the current layer.
  - Check: The ID includes “invert” and “hide,” but the provided documentation covers copying and pasting.
  - Source: https://docs.mcneel.com/rhino/8/help/en-us/commands/cut.htm#CopyToClipboard
  - [ ] Approve

- **grid showgrid toggle**: Set grid properties — Set grid spacing, visibility, axes, and viewport settings for the construction grid.
  - Then: Click Options.
  - Tip: ShowGrid toggles construction-plane grid visibility.
  - Check: The supplied documentation describes Grid and its ShowGrid option, but not the other names in the ID.
  - Source: https://docs.mcneel.com/rhino/8/help/en-us/documentproperties/grid.htm#Grid
  - [ ] Approve

- **group explode join dupborder planarsrf delete**: Group objects — Make selected objects act as one named unit so you can select and apply commands to them together.
  - Tip: Each new group receives a unique name such as Group<number>.
  - Check: The supplied documentation covers Group and related group commands, but not explode, join, dupborder, planarsrf, or delete.
  - Source: https://docs.mcneel.com/rhino/8/help/en-us/commands/group.htm
  - [ ] Approve

- **invert hide**: Select the opposite objects — Deselect selected objects and select all visible objects that were not selected.
  - Check: The ID mentions hiding, but the documentation describes the Invert selection command.
  - Source: https://docs.mcneel.com/rhino/8/help/en-us/commands/selection_commands.htm#Invert
  - [ ] Approve

- **invert lock**: Select the opposite objects — Deselect selected objects and select all visible objects that were not selected.
  - Check: The ID mentions locking, but the documentation describes the Invert selection command.
  - Source: https://docs.mcneel.com/rhino/8/help/en-us/commands/selection_commands.htm#Invert
  - [ ] Approve

- **maximize front viewport**: Maximize the Rhino window — Maximize the Rhino application window to use more screen space.
  - Check: The documentation describes the application window, not a front viewport.
  - Source: https://docs.mcneel.com/rhino/8/help/en-us/commands/sizeapplicationwindow_commands.htm#Maximize
  - [ ] Approve

- **maximize perspective viewport**: Maximize the Rhino window — Maximize the Rhino application window to use more screen space.
  - Check: The documentation describes the application window, not a perspective viewport.
  - Source: https://docs.mcneel.com/rhino/8/help/en-us/commands/sizeapplicationwindow_commands.htm#Maximize
  - [ ] Approve

- **maximize right viewport**: Maximize the Rhino window — Maximize the Rhino application window to use more available space.
  - Tip: Restore returns the Rhino window from maximized.
  - Check: The documentation describes maximizing the Rhino application window, not a right viewport.
  - Source: https://docs.mcneel.com/rhino/8/help/en-us/commands/sizeapplicationwindow_commands.htm#Maximize
  - [ ] Approve

- **maximize top viewport**: Maximize the Rhino window — Maximize the Rhino application window to use more available space.
  - Tip: Restore returns the Rhino window from maximized.
  - Check: The documentation describes maximizing the Rhino application window, not a top viewport.
  - Source: https://docs.mcneel.com/rhino/8/help/en-us/commands/sizeapplicationwindow_commands.htm#Maximize
  - [ ] Approve

## 2. Passed (100)

- **boundingbox**: Create a bounding box — Create a box around selected objects to see their outer limits or report their dimensions.
- **circle**: Draw a circle — Draw a circle from a center and radius when you need a round curve.
- **circle tangent**: Draw a tangent circle — Draw a circle that touches curves at selected locations.
- **commandhistory**: View command history — Open a window showing recently used command lines from the current Rhino session.
- **copy**: Copy objects — Make duplicates of selected objects so you can use the same shapes elsewhere.
- **copytoclipboard**: Copy objects — Copies selected objects to the Clipboard so you can paste them elsewhere.
- **cplane object**: Set the construction plane — Set the active viewport’s drawing surface, origin, and directions to help place geometry accurately.
- **curvaturegraph**: Show curvature graphs — Displays graphs on curves, surfaces, or SubDs to visually evaluate their curvature.
- **curvaturegraphoff**: Turn off curvature graphs — Turns off the displayed curvature graphs.
- **curve**: Draw a control-point curve — Draw a curve from control point locations.
- **curveboolean**: Create curves from regions — Trim, split, and join overlapping curves to create chosen regions as planar curves.
- **cut**: Cut objects — Remove selected objects from the model and place them on the Clipboard for pasting elsewhere.
- **delete**: Delete objects — Remove selected objects or parts from the model when you no longer need them.
- **deletesubcrv**: Delete part of a curve — Remove the portion of a curve between two selected locations.
- **dupborder**: Create boundary curves — Create curves around selected objects’ boundaries when you need their outlines as separate curves.
- **dupedge**: Create edge curves — Create curves from selected surface, mesh, or SubD edges for use as separate curves.
- **explode**: Break objects apart — Break objects into components when you need to work with their individual parts.
- **extend**: Extend a curve — Lengthen or shorten a curve to a boundary, a typed length, or a picked point.
- **extractsrf**: Extract faces — Separate or copy faces from a polysurface, Extrusion, or SubD so you can work with them independently.
- **extractwireframe**: Extract wireframe curves — Create curves that duplicate displayed surface, polysurface, and mesh edges for separate use.
- **extrude crv**: Extrude a curve — Create a surface by tracing a curve in a straight line.
- **extrudecrvalongcrv**: Extrude along a curve — Create a surface by tracing one curve along another curve to follow a curved path.
- **extrudesrf**: Extend a surface into a solid — Make a solid by tracing a surface’s edges in a straight line.
- **fillet**: Round two curves — Add a tangent arc between two curves, trimming or extending them to meet it.
- **filletsrf**: Round between surfaces — Create a constant-radius rounded surface between two surfaces.
- **group**: Group objects — Create one named unit so selected objects can be selected and changed together.
- **help**: Open command help — Open the Help panel to find help for the command currently running.
- **hide**: Hide objects — Conceal selected objects so they are not visible.
- **intersect**: Find where objects meet — Create curves or points where two objects meet.
- **invert**: Invert the selection — Deselect all selected objects and select all visible objects that were not selected.
- **join**: Join objects — Connect selected objects into one object, so curves, surfaces, polysurfaces, or meshes act as a single object.
- **lock**: Lock objects — Prevent selected objects from being selected for editing while keeping them visible and available for snapping.
- **loft**: Loft through curves — Create a surface through selected profile curves to define the surface shape.
- **mirror**: Mirror objects — Create a mirror-image copy of objects to place matching geometry on the other side of a plane.
- **move**: Move objects — Move selected objects from one point to another, including by dragging or nudging them.
- **movehole**: Move holes — Move one or more holes in a planar surface to a new location.
- **networksrf**: Create a network surface — Create a surface from crossing curves arranged as a network.
- **new**: Create a new model — Create a new Rhino model from a template containing settings such as geometry, layers, units, and tolerances.
- **offset**: Copy a curve at a distance — Copies a curve at a specified distance, helping you create a matching outline or boundary.
- **offsetcrvonsrf**: Copy a curve on a surface — Copies a curve on a surface at a specified distance while keeping the copied curve on that surface.
- **offsetsrf**: Copy a surface at a distance — Copies a surface or polysurface at a specified distance to help create a matching outer or inner surface.
- **open**: Open a file — Open a Rhino or supported-format file in the current Rhino window.
- **optionspage advancedsettings**: Open Advanced options — Open the Rhino Options dialog at the Advanced page to manage advanced settings.
- **optionspage displaymodes**: Open Display Modes options — Open the Rhino Options dialog at Display Modes to manage display settings.
- **optionspage plugins**: Open plug-in options — Open the Rhino Options dialog at Plug-ins to manage plug-in settings.
- **orient3pt**: Orient objects by three points — Move or copy and rotate objects by matching three reference points to three target points.
- **ortho toggle**: Restrict cursor movement — It restricts cursor movement to multiples of a chosen angle from the last point.
- **paste**: Paste objects — Insert objects from the Clipboard while restoring their properties and location.
- **planar**: Keep points at one elevation — It keeps successive picked points at the same construction-plane elevation.
- **planarsrf**: Create a planar surface — Create a flat surface from curves that define its edges and lie in the same plane.
- **point**: Place one point — Draws one point object at a location you choose.
- **pointsoff**: Turn off points — Hide control points and edit points so your objects display without these editing markers.
- **pointson**: Show control points — Displays control points or grips so you can change an object’s shape.
- **polyline**: Draw connected segments — Draws joined line or arc segments for connected shapes.
- **print**: Print a viewport or layout — Print an image of viewport contents, with controls for choosing, positioning, scaling, and styling the printed result.
- **project**: Project objects onto surfaces — Move curves or points in a chosen direction onto target surfaces to create matching curves or points.
- **projecttocplane**: Flatten objects to a plane — Flatten objects onto the construction plane in the current viewport.
- **properties**: Manage object properties — Manage properties for selected objects, or view viewport properties when nothing is selected.
- **rebuild**: Rebuild curves or surfaces — Reconstruct selected curves or surfaces with a chosen degree and number of control points.
- **rectangle**: Draw a rectangle — Draw a closed rectangular outline from two points or by choosing another drawing method.
- **redo**: Redo a change — Restore a geometry change that you previously reversed with Undo.
- **removefromgroup**: Remove objects from a group — Detach selected objects from the group that contains them.
- **render**: Render the model — Create a color image of your model using the current renderer.
- **rotate**: Rotate objects — Turn objects around an axis perpendicular to the active construction plane.
- **rotate3d**: Rotate in 3D — Turn objects around an axis you define anywhere in 3-D space.
- **runscript**: Run a script — Run a script that was loaded earlier to perform its programmed actions.
- **save**: Save the model — Saves your current model so you can keep your work in a file.
- **scale**: Scale objects — Changes selected objects’ size equally in the X, Y, and Z directions.
- **scale1d**: Scale in one direction — Change selected objects’ size in one direction without changing their other directions.
- **selall**: Select everything — Select all objects in the model so you can work with them together.
- **selclosedcrv**: Select closed curves — Select all closed curves in the model for editing or other commands.
- **selcolor**: Select by display color — Select objects with a chosen display color or material color in the active viewport.
- **selcrv**: Select all curves — Selects every curve in the model so you can work with them together.
- **selpolysrf**: Select all polysurfaces — Selects every polysurface in the model so you can work with them together.
- **selpt**: Select all points — Selects every point object in the model so you can work with them together.
- **selsrf**: Select all surfaces — Selects every surface in the model so you can work with them together.
- **selwindow**: Select inside a window — Select objects by dragging a rectangle that fully encloses them.
- **setobjectdisplaymode mode**: Set object display mode — Give selected objects their own display mode in the current viewport.
- **setobjectdisplaymode mode trans shaded**: Set object display mode — Set how selected objects display in the current viewport without changing their display in other viewports.
- **setobjectdisplaymode mode useview**: Use the viewport display mode — Make selected objects follow the display mode of the current viewport.
- **show**: Show hidden objects — Show all hidden objects again so they are visible.
- **showselected**: Show selected hidden objects — Show selected hidden objects so you can see them again.
- **snap toggle**: Toggle grid snapping — Turn grid snapping on or off so the marker moves between evenly spaced grid points.
- **split**: Split objects apart — Divide objects into parts using other objects as cutters.
- **sweep1**: Sweep along one rail — Make a surface through cross-section curves along one curve that defines an edge.
- **sweep2**: Sweep along two rails — Make a surface through cross-section curves between two curves that define its edges.
- **trim**: Trim away parts — Cut and delete selected parts of an object where they meet another object.
- **tweencurves sample points**: Create curves between curves — Create curves between two open or closed curves to make intermediate shapes.
- **undo**: Undo a change — Reverse recent changes to objects when you want to return to an earlier result.
- **undoview**: Undo a view change — Reverse recent changes to the view when you want to return to an earlier view.
- **ungroup**: Ungroup selected objects — Remove the group status from a selected group so its objects are no longer grouped.
- **unlock**: Unlock objects — Unlocks all locked objects so you can edit them again.
- **viewportproperties**: Manage viewport properties — Open the View page in the Properties panel to manage viewport properties.
- **zoom**: Zoom the view — Move the viewport camera toward or away from a target point to see more or less of your model.
- **zoom all extents**: Show all objects everywhere — Show all objects in every viewport so the whole model is visible.
- **zoom all selected**: Show selected objects everywhere — Show all selected objects in every viewport so you can view them together.
- **zoom extents**: Show all objects — Show all objects in the current view so the whole model is visible.
- **zoom selected**: Show selected objects — Show all selected objects in the current view so you can focus on them.
- **zoom target**: Zoom around a target — Zoom toward or away from a chosen center point, especially useful for rotating a perspective view around that point.
- **zoom window**: Zoom to a window — Zoom to the area inside a rectangle so you can focus on part of your drawing.

## 3. No official page (5)
srfpts, tsinsertedgeexact, tssmoothtoggle, tsweld, units