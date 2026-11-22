// Plain-English explanations for commands, written for someone who has never used CAD.
// One shared dictionary for AutoCAD, Rhino and Photoshop: entries match on words in the
// command's name/description, most specific first.
import type { Binding } from "./keys";

export const TOPICS = [
  "Files & saving",
  "Undo, copy & paste",
  "Picking things",
  "Looking around",
  "Drawing",
  "Changing shapes",
  "Moving & arranging",
  "Show, hide & lock",
  "Layers & groups",
  "Measuring & notes",
  "Drawing helpers",
  "Painting & touch-up",
  "Color & light",
  "Panels & help",
  "Other",
] as const;
export type Topic = (typeof TOPICS)[number];

interface Entry {
  re: RegExp;
  topic: Topic;
  plain: string;
  title?: string; // used when the binding has no description
  kind?: Binding["kind"]; // only match this kind
}

const E = (re: RegExp, topic: Topic, plain: string, title?: string, kind?: Binding["kind"]): Entry => ({ re, topic, plain, title, kind });

// Order matters: first match wins, so specific phrases come before single words.
const DICT: Entry[] = [
  // Phrases that contain more general words (copy, line...) go first.
  E(/\binvert hide\b/, "Show, hide & lock", "Hides everything except what you picked.", "Hide everything else"),
  E(/\binvert lock\b/, "Show, hide & lock", "Locks everything except what you picked.", "Lock everything else"),
  E(/\berase\b/, "Changing shapes", "Removes what you picked.", "Delete"),
  E(/\b(tween ?curves?\w*)\b/, "Drawing", "Draws in-between curves that blend from one curve to another.", "In-between curves"),
  E(/\bdup(licate)? layer\b/, "Layers & groups", "Makes a copy of the current layer.", "Duplicate layer"),
  E(/\bmerge down\b/, "Layers & groups", "Combines this layer with the one below it.", "Merge down"),
  E(/\bstamp visible\b/, "Layers & groups", "Combines everything you see into one new layer, keeping the originals.", "Stamp visible"),
  E(/\bcommand line\b|\bcommandline\b/, "Panels & help", "Shows or hides the box where you type commands.", "Command line"),
  // Files & saving
  E(/\bsave ?as\b/, "Files & saving", "Saves a copy under a new name or in a new place.", "Save as"),
  E(/\b(q?save|bsave)\b/, "Files & saving", "Saves your work so you don't lose it.", "Save"),
  E(/\bnew layer\b/, "Layers & groups", "Adds a new layer, like a fresh sheet of tracing paper on top.", "New layer"),
  E(/\b(open|aiopen)\b/, "Files & saving", "Opens a file you saved before.", "Open"),
  E(/\bnew\b/, "Files & saving", "Starts a new, empty file.", "New"),
  E(/\b(print|plot|3dprint|publish)\b/, "Files & saving", "Sends your work to a printer or saves it as a PDF.", "Print"),
  E(/\bnext drawing\b/, "Files & saving", "Switches to the next file you have open.", "Next drawing"),
  E(/\b(export|exporttoautocad|wblock)\b/, "Files & saving", "Saves your work in a format other programs can open.", "Export"),
  E(/\b(import|insert|xref|xattach|attach)\b/, "Files & saving", "Brings another file or saved symbol into this one.", "Insert"),
  E(/\bclose\b/, "Files & saving", "Closes the current file or panel.", "Close"),

  // Undo, copy & paste
  E(/\bundo\b|\bu\b/, "Undo, copy & paste", "Takes back your last action. Press again to go further back.", "Undo"),
  E(/\bredo\b|\bmredo\b/, "Undo, copy & paste", "Brings back what you just undid.", "Redo"),
  E(/\btoggle state\b/, "Undo, copy & paste", "Flips between before and after your last change, so you can compare.", "Before / after"),
  E(/\bcopy w\/? ?base|copybase\b/, "Undo, copy & paste", "Copies with a grab point you choose, so it pastes exactly where you want.", "Copy with grab point"),
  E(/\bpaste as block|pasteblock\b/, "Undo, copy & paste", "Pastes what you copied as one single symbol (a block).", "Paste as block"),
  E(/\bpaste\b|\bpasteclip\b/, "Undo, copy & paste", "Puts what you copied or cut into the file.", "Paste"),
  E(/\bcut\b|\bcutclip\b/, "Undo, copy & paste", "Removes what you picked and keeps it ready to paste somewhere else.", "Cut"),
  E(/\bcopy\b|\bcopyclip\b/, "Undo, copy & paste", "Copies what you picked so you can paste it somewhere else.", "Copy", "shortcut"),

  // Picking things
  E(/\bselect all\b|\bselall\b/, "Picking things", "Picks everything in the file at once.", "Select all"),
  E(/\bdeselect\b|\bselnone\b/, "Picking things", "Lets go of everything you've picked.", "Deselect"),
  E(/\binverse sel|\bselect inverse|\binvert selection/, "Picking things", "Swaps what's picked with what isn't.", "Inverse selection"),
  E(/\bmarquee\b/, "Picking things", "Picks a rectangle or oval area of the image.", "Marquee"),
  E(/\blasso\b/, "Picking things", "Picks an area by drawing around it freehand.", "Lasso"),
  E(/\bquick mask\b/, "Picking things", "Paint over an area to pick it, then switch back to see it selected.", "Quick mask"),
  E(/\bpath select/, "Picking things", "Picks a drawn path so you can move or change it.", "Path select"),
  E(/\bqselect|quick select\b/, "Picking things", "Picks everything that matches, like all red lines.", "Quick select"),
  E(/\bselect\b|\bsel\w*\b/, "Picking things", "Picks things so you can work with them.", "Select"),

  // Looking around
  E(/\bzoom (extents|all)\b|\bzoom _?e\b|\bze\b/, "Looking around", "Zooms out so you can see everything at once.", "Zoom to everything"),
  E(/\bzoom window\b/, "Looking around", "Drag a box around an area to zoom into just that part.", "Zoom to a box"),
  E(/\bzoom in\b/, "Looking around", "Moves closer so you can see detail.", "Zoom in"),
  E(/\bzoom out\b/, "Looking around", "Moves back so you can see more.", "Zoom out"),
  E(/\bfit\b/, "Looking around", "Fits the whole picture on your screen.", "Fit on screen"),
  E(/\b100%/, "Looking around", "Shows the image at its true size, pixel for pixel.", "Actual size"),
  E(/\bzoom\b/, "Looking around", "Moves closer to or farther from your work.", "Zoom"),
  E(/\b(pan|hand)\b/, "Looking around", "Slides your view around without changing anything.", "Pan"),
  E(/\b(3d)?orbit\b|\brotate view\b|\b3do\b/, "Looking around", "Turns the view around your model, like walking around it.", "Orbit"),
  E(/\b(3d)?walk\b|\b3dw\b/, "Looking around", "Walks through your model like a first-person game.", "Walk"),
  E(/\btop( view)?\b|\bplan\b/, "Looking around", "Looks straight down at your model from above, like a floor plan.", "Top view"),
  E(/\bfront( view)?\b/, "Looking around", "Looks at your model straight from the front.", "Front view"),
  E(/\bright( view)?\b/, "Looking around", "Looks at your model straight from the right side.", "Right view"),
  E(/\bpersp\w*\b/, "Looking around", "Shows your model in 3D, the way your eye sees it.", "Perspective view"),
  E(/\bnext viewport\b|\bvports?\b|\bviewport/, "Looking around", "Switches to (or sets up) the view windows on screen.", "Viewports"),
  E(/\bclean screen\b|\bscreen mode\b|\bcleanscreen/, "Looking around", "Hides the toolbars so your work fills the screen.", "Full screen"),
  E(/\bisoplane\b/, "Drawing helpers", "Switches which side of an isometric (fake 3D) drawing you're drawing on.", "Isoplane"),
  E(/\b(regen|redraw)\w*\b/, "Looking around", "Refreshes the screen if things look wrong.", "Refresh screen"),
  E(/\bshade\w*|\bvisualstyles?\b|\brender\w*\b/, "Looking around", "Changes how your model looks: wireframe, shaded or realistic.", "Display style"),

  // Show, hide & lock
  E(/\bshow selected\b|\bshowselected\b/, "Show, hide & lock", "Brings back only the hidden things you pick.", "Show some"),
  E(/\bpoints on\b|\bpointson\b/, "Show, hide & lock", "Shows the control points that shape a curve or surface, so you can drag them.", "Show control points"),
  E(/\bpoints off\b|\bpointsoff\b/, "Show, hide & lock", "Hides the control points again.", "Hide control points"),
  E(/\bunlock\b/, "Show, hide & lock", "Lets you pick and change locked things again.", "Unlock"),
  E(/\block\b/, "Show, hide & lock", "Freezes things so you can't pick or change them by accident.", "Lock"),
  E(/\bhide\b|\bhideobjects\b/, "Show, hide & lock", "Makes what you picked invisible. It's still there, just out of the way.", "Hide"),
  E(/\bshow\b|\bunisolate\b/, "Show, hide & lock", "Brings back everything you hid.", "Show"),
  E(/\bisolate\w*\b/, "Show, hide & lock", "Hides everything except what you picked.", "Isolate"),

  // Layers & groups
  E(/\bungroup\b/, "Layers & groups", "Splits a group back into separate pieces.", "Ungroup"),
  E(/\bgroup\b/, "Layers & groups", "Bundles things together so they move as one.", "Group"),
  E(/\blayer\w*\b|\bla\b/, "Layers & groups", "Opens your layers: sheets you can show, hide or lock separately.", "Layers"),
  E(/\bbedit\b|\bbclose\b|\bbaction\b/, "Layers & groups", "Edits a saved symbol (block); every copy updates.", "Edit block"),
  E(/\bblock\b/, "Layers & groups", "Saves things as one reusable symbol (a block), like a door or a chair.", "Make block"),

  // Drawing
  E(/\b(3d)?poly(line)?\b|\bpline\b|\b3p\b/, "Drawing", "Draws connected straight lines as one piece.", "Polyline"),
  E(/\bpolygon\b/, "Drawing", "Draws a shape with equal sides, like a hexagon.", "Polygon"),
  E(/\bline\b|\bxline\b|\bray\b/, "Drawing", "Draws a straight line between two points you click.", "Line"),
  E(/\barc\b/, "Drawing", "Draws a curve that's part of a circle.", "Arc"),
  E(/\bcircle\b/, "Drawing", "Draws a circle: click the center, then drag out the size.", "Circle"),
  E(/\brect\w*\b/, "Drawing", "Draws a rectangle from two corners.", "Rectangle"),
  E(/\bellipse\b/, "Drawing", "Draws an oval.", "Ellipse"),
  E(/\b(spline|curve|interpcrv|crv)\b/, "Drawing", "Draws a smooth, flowing curve through the points you click.", "Curve"),
  E(/\b(b?hatch)\b/, "Drawing", "Fills an area with a pattern or a solid color.", "Hatch"),
  E(/\b(m?text|dtext|type)\b/, "Measuring & notes", "Adds words to your work.", "Text"),
  E(/\bpoint\b/, "Drawing", "Places a single dot at a spot.", "Point"),
  E(/\b(box|cylinder|sphere|cone|torus|wedge|pyramid)\b/, "Drawing", "Makes a basic 3D solid shape.", "3D shape"),
  E(/\bextrude\w*\b/, "Drawing", "Pulls a flat shape into 3D, like pushing dough through a cookie cutter.", "Extrude"),
  E(/\bloft\b/, "Drawing", "Stretches a skin between several curves, like a tent over poles.", "Loft"),
  E(/\brevolve\b/, "Drawing", "Spins a side outline around an axis to make a round 3D shape, like a vase.", "Revolve"),
  E(/\bsweep\d?\b/, "Drawing", "Slides a cross-section along a path, like piping icing.", "Sweep"),
  E(/\b(surfblend|blendsrf|\w*srf|surface)\b/, "Drawing", "Makes a surface: a thin 3D skin.", "Surface"),
  E(/\b3dface\b|\b3f\b/, "Drawing", "Makes a flat 3D face from three or four corners.", "3D face"),
  E(/\bpen\b/, "Drawing", "Draws precise paths and curves by placing points.", "Pen"),
  E(/\bshapes?\b/, "Drawing", "Draws rectangles, circles and other shapes.", "Shapes"),
  E(/\bgradient\b/, "Painting & touch-up", "Fills with a smooth blend from one color to another.", "Gradient"),

  // Changing shapes
  E(/\btrim\b/, "Changing shapes", "Cuts off the part of a line that sticks past another line.", "Trim"),
  E(/\bextend\b/, "Changing shapes", "Stretches a line until it touches another one.", "Extend"),
  E(/\boffset\w*\b/, "Changing shapes", "Makes a parallel copy at a set distance, like an outline around a shape.", "Offset"),
  E(/\bfillet\w*\b/, "Changing shapes", "Rounds off a sharp corner.", "Fillet (round a corner)"),
  E(/\bchamfer\w*\b/, "Changing shapes", "Cuts a sharp corner off at an angle.", "Chamfer (cut a corner)"),
  E(/\bexplode\b/, "Changing shapes", "Breaks one combined object back into its separate pieces.", "Explode"),
  E(/\bjoin\b/, "Changing shapes", "Connects separate pieces into one.", "Join"),
  E(/\bbreak\b|\bsplit\b/, "Changing shapes", "Splits one object into two.", "Break / split"),
  E(/\bstretch\b/, "Changing shapes", "Pulls part of a shape to make it longer or shorter.", "Stretch"),
  E(/\b(3d)?scale\w*\b|\b3s\b/, "Changing shapes", "Makes things bigger or smaller.", "Scale"),
  E(/\b(boolean\w*|union|difference|subtract|intersect)\b/, "Changing shapes", "Combines solid shapes, or cuts one out of another.", "Combine solids"),
  E(/\bboundary\b|\bregion\b/, "Changing shapes", "Turns a closed outline into one solid area.", "Boundary"),
  E(/\btransform\b/, "Changing shapes", "Resize, turn or skew what you picked by dragging its handles.", "Free transform"),
  E(/\bcrop\b/, "Changing shapes", "Cuts away the edges you don't want.", "Crop"),
  E(/\brebuild\b|\bsmooth\b|\bfair\b/, "Changing shapes", "Cleans up a curve or surface so it's smoother.", "Smooth"),

  // Moving & arranging
  E(/\b(3d)?move\b|\b3m\b/, "Moving & arranging", "Picks things up and puts them somewhere else.", "Move"),
  E(/\bcopy\b/, "Moving & arranging", "Makes a duplicate of the things you pick, placed where you click.", "Copy (duplicate)", "alias"),
  E(/\b(3d)?rotate\w*\b|\b3r\b/, "Moving & arranging", "Turns things around a point you choose.", "Rotate"),
  E(/\b(3d)?mirror\w*\b/, "Moving & arranging", "Makes a flipped copy, like a reflection in a mirror.", "Mirror"),
  E(/\b(3d)?array\w*\b|\b3a\b/, "Moving & arranging", "Makes many evenly spaced copies in a row, grid or circle.", "Array"),
  E(/\b(3d)?align\b/, "Moving & arranging", "Lines things up with each other.", "Align"),
  E(/\borient\b/, "Moving & arranging", "Moves and turns something to match a new position.", "Orient"),

  // Measuring & notes
  E(/\bdim\w*\b/, "Measuring & notes", "Adds a measurement line that shows a length or angle.", "Dimension"),
  E(/\bdist(ance)?\b|\bdi\b/, "Measuring & notes", "Measures the distance between two points.", "Measure distance"),
  E(/\barea\b|\baa\b/, "Measuring & notes", "Measures the area of a shape.", "Measure area"),
  E(/\bquickcalc\b|\bcalc\b/, "Measuring & notes", "Opens a calculator.", "Calculator"),
  E(/\beyedropper\b/, "Color & light", "Picks up a color from your image so you can paint with it.", "Eyedropper"),
  E(/\bhyperlink\b/, "Measuring & notes", "Attaches a web link to an object.", "Hyperlink"),
  E(/\batt\w*\b/, "Measuring & notes", "Adds or edits labeled info (like a part number) inside a block.", "Attributes"),
  E(/\b(leader|mleader)\b/, "Measuring & notes", "Adds a note with an arrow pointing at something.", "Leader note"),
  E(/\blist\b/, "Measuring & notes", "Shows all the details about what you picked.", "List info"),

  // Drawing helpers
  E(/\bortho\w*\b/, "Drawing helpers", "Keeps lines perfectly straight: only left-right or up-down.", "Ortho (straight lines)"),
  E(/\b3d object snap\b|\b3dosnap\b/, "Drawing helpers", "Makes your cursor jump to exact spots on 3D objects.", "3D object snap"),
  E(/\bsnap tracking\b|\botrack\b/, "Drawing helpers", "Shows guide lines from snap points so you can line things up.", "Snap tracking"),
  E(/\bobject snap\b|\bo?snap\b|\bosmode\b|\bos\b/, "Drawing helpers", "Makes your cursor jump to exact spots, like the end or middle of a line.", "Snap"),
  E(/\bgrid\b/, "Drawing helpers", "Shows a background grid to help you line things up.", "Grid"),
  E(/\bpolar\b/, "Drawing helpers", "Guides your lines along set angles, like 45°.", "Polar (angle guides)"),
  E(/\bdynamic ucs\b|\bducs\b/, "Drawing helpers", "Lets you draw right on the face of a 3D object.", "Draw on faces"),
  E(/\bdynamic input\b|\bdynmode\b/, "Drawing helpers", "Shows typing boxes right next to your cursor.", "Dynamic input"),
  E(/\bucs\b|\bcplane\b/, "Drawing helpers", "Moves or tilts the flat surface you draw on.", "Drawing plane"),

  // Painting & touch-up (Photoshop)
  E(/\bhistory brush\b/, "Painting & touch-up", "Paints back an earlier version of the image.", "History brush"),
  E(/\bbrush −|\bbrush -|\bsmaller brush/, "Painting & touch-up", "Makes the brush smaller.", "Smaller brush"),
  E(/\bbrush \+|\bbigger brush/, "Painting & touch-up", "Makes the brush bigger.", "Bigger brush"),
  E(/\bbrush\b/, "Painting & touch-up", "Paints with a soft or hard brush.", "Brush"),
  E(/\beraser\b/, "Painting & touch-up", "Rubs things out, like a pencil eraser.", "Eraser"),
  E(/\bheal\w*\b|\bspot\b/, "Painting & touch-up", "Paints away spots and blemishes by blending with the area around them.", "Healing"),
  E(/\bclone\b/, "Painting & touch-up", "Copies pixels from one spot and paints them onto another.", "Clone stamp"),
  E(/\bdodge\b/, "Painting & touch-up", "Brightens areas as you paint over them.", "Dodge (lighten)"),
  E(/\bburn\b/, "Painting & touch-up", "Darkens areas as you paint over them.", "Burn (darken)"),

  // Color & light
  E(/\blevels\b/, "Color & light", "Adjusts brightness and contrast using the darkest and lightest points.", "Levels"),
  E(/\bcurves\b/, "Color & light", "Fine-tunes brightness and contrast by bending a line.", "Curves"),
  E(/\bhue\b|\bsat\w*\b/, "Color & light", "Changes the colors and how strong they are.", "Hue / Saturation"),
  E(/\binvert\b/, "Color & light", "Flips every color to its opposite, like a photo negative.", "Invert colors"),
  E(/\bdefault colors\b/, "Color & light", "Resets your two paint colors to black and white.", "Default colors"),
  E(/\bswap colors\b/, "Color & light", "Swaps your two paint colors.", "Swap colors"),
  E(/\bcolou?r\b/, "Color & light", "Sets the color of what you picked or are about to draw.", "Color"),
  E(/\blight\w*\b/, "Color & light", "Adds or adjusts lights in your scene.", "Lights"),

  // Panels & help
  E(/\bhelp\b/, "Panels & help", "Opens help for whatever you're doing.", "Help"),
  E(/\b(cmd|command) history\b|\btextscr\b|\bcommandhistory\b/, "Panels & help", "Shows a list of the commands you've used.", "Command history"),
  E(/\bquick props\b|\bquickprops\b/, "Panels & help", "Shows a small box with key details of what you picked.", "Quick properties"),
  E(/\bpropert\w*\b|\bprops\b|\bch\b|\bmo\b/, "Panels & help", "Shows details like color, size and layer for what you picked.", "Properties"),
  E(/\bdesigncenter\b|\badcenter\b/, "Panels & help", "Opens a browser for blocks and styles from other files.", "DesignCenter"),
  E(/\btool palettes?\b|\btoolpalettes\b/, "Panels & help", "Opens ready-made tools and symbols you can drag in.", "Tool palettes"),
  E(/\bsheet set\b|\bsheetset\b/, "Panels & help", "Organizes your drawing sheets for a whole project.", "Sheet sets"),
  E(/\bcancel\b/, "Panels & help", "Stops whatever command you're in.", "Cancel"),
  E(/\boptions\b|\bop\b|\bsettings\b/, "Panels & help", "Opens the program's settings.", "Options"),
  E(/\bappload\b|\bap\b|\bscript\w*\b|\blisp\b/, "Panels & help", "Loads add-on programs or scripts.", "Load add-ons"),
  E(/\bmove tool\b/, "Moving & arranging", "Picks things up and puts them somewhere else.", "Move"),
  // Longer command names from real AutoCAD / Rhino alias lists (checked after the everyday words above).
  // Everyday commands whose names contain other words (from real acad.pgp / Rhino alias lists).
  E(/\b(match ?prop|painter)\b/, "Changing shapes", "Copies the look (color, layer, line style) from one thing onto others.", "Match properties"),
  E(/\b(text ?edit|ddedit|mtedit)\b/, "Measuring & notes", "Edits text that's already in your drawing.", "Edit text"),
  E(/\bspell\b/, "Measuring & notes", "Checks the spelling of your text.", "Spell check"),
  E(/\b(q?m?leader\w*)\b/, "Measuring & notes", "Adds a note with an arrow pointing at something.", "Leader note"),
  E(/\btable\w*\b/, "Measuring & notes", "Adds or edits a table, like a spreadsheet in your drawing.", "Table"),
  E(/\b(center ?line|center ?mark)\b/, "Measuring & notes", "Adds center lines or center marks to show the middle of shapes.", "Center marks"),
  E(/\bmeasure ?geom\b/, "Measuring & notes", "Measures distance, angle, area or radius by clicking.", "Measure"),
  E(/\b(divide|measure)\b/, "Drawing", "Places evenly spaced points (or blocks) along a line.", "Divide / measure along"),
  E(/\btolerance\b/, "Measuring & notes", "Adds engineering tolerance symbols.", "Tolerance"),
  E(/\b(ddstyle|style|text ?style|text ?align|c?table ?style)\b/, "Measuring & notes", "Sets up how text looks: font and size.", "Text style"),
  E(/\b(ltype|linetype|ddltype)\b/, "Layers & groups", "Sets the line style: solid, dashed, dotted.", "Line style"),
  E(/\bltscale\b/, "Layers & groups", "Sets how big the dashes in dashed lines look.", "Dash size"),
  E(/\b(lweight|lineweight)\b/, "Layers & groups", "Sets how thick lines print and display.", "Line thickness"),
  E(/\bdraw ?order\b|\bhatch ?to ?back\b/, "Layers & groups", "Puts things in front of or behind each other.", "Bring forward / send back"),
  E(/\bpurge\b/, "Files & saving", "Cleans out unused stuff (layers, blocks, styles) to make the file smaller.", "Purge (clean up file)"),
  E(/\b(quit|exit)\b/, "Files & saving", "Closes the program.", "Quit"),
  E(/\brename\b/, "Files & saving", "Renames layers, blocks, styles and other named things.", "Rename"),
  E(/\b(export\w*|e?pdf\w*|dwfx?)\b/, "Files & saving", "Saves your work in a format other programs can open, like PDF.", "Export"),
  E(/\b(preview|plot ?stamp)\b/, "Files & saving", "Shows what your printout will look like.", "Print preview"),
  E(/\b(drawing ?recovery)\b/, "Files & saving", "Brings back drawings after a crash.", "Recover drawings"),
  E(/\b(units|ddunits)\b/, "Drawing helpers", "Sets the units you work in: inches, feet, millimeters.", "Units"),
  E(/\b(d?dsettings|ddrmodes|ddgrips|grips)\b/, "Drawing helpers", "Opens drafting settings for snaps, grid and grips.", "Drafting settings"),
  E(/\b(ptype|ddptype)\b/, "Drawing helpers", "Sets how points look on screen.", "Point style"),
  E(/\bucs ?man\b|\bdducsp?\b/, "Drawing helpers", "Manages saved drawing planes.", "Drawing planes"),
  E(/\b\w*constraint\w*\b|\bc?b?c?parameters?\b|\bbparameter\b/, "Drawing helpers", "Adds rules that keep shapes connected or sized, like 'always parallel'.", "Constraints"),
  E(/\b(set ?var)\b/, "Panels & help", "Changes an advanced setting by name.", "Settings variable"),
  E(/\b(toolbar|quick ?cui|cui)\b/, "Panels & help", "Customizes toolbars and menus.", "Customize toolbars"),
  E(/\b(show ?palettes|hide ?palettes|ds ?viewer)\b/, "Panels & help", "Shows or hides all the side panels at once.", "Show / hide panels"),
  E(/\b(nav ?v?cube|nav ?s?wheel|navs\w*)\b/, "Looking around", "Shows navigation controls for turning and moving your view.", "View navigation"),
  E(/^view$|\b(ddview|new ?view|view ?go|view ?play|nview|vgo)\b/, "Looking around", "Saves views and jumps back to them.", "Saved views"),
  E(/\b(d?d?vpoint|dview)\b/, "Looking around", "Sets the 3D direction you look from.", "View direction"),
  E(/\b(vscurrent|set ?object ?display ?mode|display ?mode)\b/, "Looking around", "Changes how things look: wireframe, shaded or realistic.", "Display style"),
  E(/\b(camera|flat ?shot|new ?shot|edit ?shot)\b/, "Looking around", "Sets up camera views or flat snapshots of your 3D model.", "Camera / snapshot"),
  E(/\b(mspace|pspace|tilemode|mview|layout)\b/, "Looking around", "Switches between your model and the printable sheet layouts.", "Model / layout"),
  E(/\b(curvature ?graph\w*|analysis\w*|zebra)\b/, "Looking around", "Shows how smooth a curve or surface is, with colors or stripes.", "Smoothness check"),
  E(/\b(bounding ?box)\b/, "Measuring & notes", "Draws the smallest box that fits around what you picked.", "Bounding box"),
  E(/\b(arrowhead)\b/, "Measuring & notes", "Adds an arrowhead to the end of a curve.", "Arrowhead"),
  E(/\b(geographic ?location|north\w*)\b/, "Measuring & notes", "Sets where on Earth your project is, and which way is north.", "Location"),
  E(/\b(d?d?insert|classic ?insert|insert ?obj)\b/, "Files & saving", "Brings in a block or another object.", "Insert"),
  E(/\b(image\w*|x ?clip|x ?bind|external ?references|pdf ?shx|point ?cloud\w*)\b/, "Files & saving", "Brings in or manages images, PDFs and linked drawings.", "Images & linked files"),
  E(/\b(paste ?spec)\b/, "Undo, copy & paste", "Pastes in a special format you choose.", "Paste special"),
  E(/\b(filter)\b/, "Picking things", "Picks only things that match rules you set.", "Filter selection"),
  E(/\b(delete|erase)\b/, "Changing shapes", "Removes what you picked.", "Delete"),
  E(/\b(lengthen)\b/, "Changing shapes", "Makes a line or arc longer or shorter by an amount.", "Lengthen"),
  E(/\b(p ?edit|spl(ine)? ?edit|spline ?edit|hatch ?edit|change|thickness)\b/, "Changing shapes", "Edits the shape or settings of a line, curve or hatch.", "Edit shape"),
  E(/\b(cv ?\w+|srf ?pts|insert ?control ?point|remove ?control ?point)\b/, "Show, hide & lock", "Shows or edits the control points that shape a curve or surface.", "Control points"),
  E(/\bmesh\w*|\b(crease|uncrease|refine|smooth ?(more|less))\b|\bts ?\w+\b/, "Changing shapes", "Shapes soft, smooth (SubD/mesh) models: smoothing, creases, welding.", "Smooth shapes (mesh/SubD)"),
  E(/\b(slice|section\w*|split|jog ?section|generate ?section)\b/, "Changing shapes", "Cuts a 3D model with a plane, to see or split it.", "Cut / section"),
  E(/\b(interfere|check ?standards|standards)\b/, "Measuring & notes", "Checks your model for clashes or rule problems.", "Check"),
  E(/\b(poly ?solid|solid|surf ?sculpt|convtomesh)\b/, "Drawing", "Makes a solid 3D shape.", "Solid"),
  E(/\b(donut|doughnut)\b/, "Drawing", "Draws a filled ring.", "Donut"),
  E(/\b(m ?line)\b/, "Drawing", "Draws several parallel lines at once, like a wall.", "Multiline"),
  E(/\b(planar|patch|network ?srf|surf\w*|\w+srf)\b/, "Drawing", "Makes a surface: a thin 3D skin.", "Surface"),
  E(/\b(dup ?border|dup ?edge|extract ?wireframe)\b/, "Drawing", "Copies the edges of a surface or solid as curves.", "Copy edges as curves"),
  E(/\b(project\w*|pull)\b/, "Drawing", "Presses curves onto a surface or the drawing plane.", "Project"),
  E(/\b(curve ?boolean|\w*boolean\w*)\b/, "Changing shapes", "Combines shapes, or cuts one out of another.", "Combine shapes"),
  E(/\b(move ?hole)\b/, "Moving & arranging", "Moves a hole in a surface.", "Move hole"),
  E(/\b(orient\w*)\b/, "Moving & arranging", "Moves and turns something to match a new position.", "Orient"),
  E(/\b(point ?light|free ?point|materials?|mat ?browser ?open|material ?map|rpref|render\w*)\b/, "Color & light", "Sets up lights, materials and rendering.", "Lights & materials"),
  E(/\b(\w*script|rs)\b/, "Panels & help", "Runs a script or add-on.", "Run script"),
  E(/\b(markup|db ?connect|data ?link\w*|data ?extraction|activity\w*|act(record|usermessage|userinput|stop)|all ?play|sequence ?play|assistant\w*|push ?to ?docs\w*|qv\w+|bsearch|bvstate|bdetect|coordination\w*|graphics ?config|input ?search\w*|thumbsave)\b/, "Panels & help", "An advanced AutoCAD tool or panel.", undefined),
  E(/\bpartial ?open\b/, "Files & saving", "Opens only part of a big drawing, to keep things fast.", "Partial open"),
  E(/\bquick ?properties\b/, "Panels & help", "Shows a small box with key details of what you picked.", "Quick properties"),
  E(/\bunisolate ?objects\b/, "Show, hide & lock", "Brings back everything you hid.", "Show all"),
];

export interface Explained {
  title: string;
  plain: string;
  topic: Topic;
  known: boolean; // false = generic fallback text
  steps?: string[]; // what the app asks next, in order
  tip?: string; // one "good to know" line
  editions?: string; // e.g. "AutoCAD (not LT)"
  /** Written from the menu name only (no official docs). */
  guess?: boolean;
  /** AI-written from the docs but not yet double-checked (status "ai-unreviewed"). */
  unchecked?: boolean;
  /** Extra everyday words for search only (e.g. the rules text "round a corner" behind a docs-based title). */
  words?: string;
}

/** One reviewed explanation as stored in packs/explain/<app>.json. */
export interface ExplainDataEntry {
  title: string | null;
  plain: string | null;
  topic: string | null;
  steps: string[];
  status: "rules" | "ai-unreviewed" | "ai-checked" | "ai-guess" | "reviewed" | "unknown";
  unsure?: boolean;
  tip?: string;
  kind?: string;
  source?: string | null;
  issue?: string;
  editions?: string;
  /** Everyday search words ("round corner"), not shown. */
  words?: string[];
}

/** A pack's explanation file: maps canonical command ids to explanations. */
export interface ExplainData {
  schema: number;
  app: string;
  generated: string;
  entries: Record<string, ExplainDataEntry>;
}

/** Canonical key for a command: lowercased, leading macro marks stripped, spaces collapsed.
 *  "_Zoom _Extents" -> "zoom extents", "*FILLET" -> "fillet", "-ACTSTOP" -> "actstop". */
export function explainId(command: string): string {
  return command
    .split(/\s+/)
    .map((w) => w.replace(/^[*_!'\-]+/, ""))
    .filter(Boolean)
    .join(" ")
    .toLowerCase();
}

/** Lowercased name text to match against: "_Zoom _Extents" -> "zoom extents". */
function clean(t: string): string {
  return t.replace(/[*_'!^]/g, " ").replace(/(^|\s)-+/g, "$1");
}

function haystack(b: Binding): string {
  return clean(`${b.description ?? ""} ${b.command}`)
    .replace(/([a-z])([A-Z])/g, "$1 $2")
    .toLowerCase()
    .replace(/\s+/g, " ")
    .trim();
}

/** "_CommandHistory" -> "Command History", "*3DORBIT" -> "3dorbit". */
export function prettyCommand(cmd: string): string {
  const s = clean(cmd)
    .replace(/([a-z])([A-Z])/g, "$1 $2")
    .replace(/\s+/g, " ")
    .trim();
  if (!s) return cmd;
  const lower = s === s.toUpperCase() ? s.toLowerCase() : s;
  return lower.charAt(0).toUpperCase() + lower.slice(1);
}

/** A user macro that chains several commands, e.g. "group EXPLODE JOIN DUPBORDER". */
function macroSteps(b: Binding): string[] | null {
  if (b.kind !== "alias") return null;
  const steps = clean(b.command).split(/\s+/).filter(Boolean);
  return steps.length >= 4 ? steps.map((w) => prettyCommand(w).toLowerCase()) : null;
}

export function explain(b: Binding): Explained {
  const steps = macroSteps(b);
  if (steps) {
    return {
      title: "Your combo",
      plain: `Your own shortcut that does several steps in a row: ${steps.join(" → ")}.`,
      topic: "Other",
      known: true,
    };
  }
  const h = haystack(b);
  for (const e of DICT) {
    if (e.kind && e.kind !== b.kind) continue;
    if (e.re.test(h)) {
      // Typed commands: the app's "description" is usually just the raw command name (FILLET),
      // so the friendly title wins. Keyboard shortcuts keep the app's own wording.
      const title = b.kind === "alias" ? (e.title ?? b.description ?? prettyCommand(b.command)) : (b.description ?? e.title ?? prettyCommand(b.command));
      return { title, plain: e.plain, topic: e.topic, known: true };
    }
  }
  const title = b.description ?? prettyCommand(b.command);
  return {
    title,
    plain: b.kind === "alias" ? `A shortcut that starts the ${title} command.` : `Runs ${title}.`,
    topic: "Other",
    known: false,
  };
}

/** Like explain(), but a reviewed data entry (packs/explain/<app>.json) wins when it has
 *  a real explanation. Entries with plain=null or no entry at all fall back to the rules. */
export function explainFromData(b: Binding, data?: ExplainData | null): Explained {
  const entry = data?.entries?.[explainId(b.command)];
  const plain = entry?.plain?.trim();
  if (entry && plain) {
    const base = explain(b);
    const topic = (TOPICS as readonly string[]).includes(entry.topic ?? "") ? (entry.topic as Topic) : base.topic;
    const title = entry.title?.trim() || base.title;
    const steps = (entry.steps ?? []).map((s) => s.trim()).filter(Boolean);
    const tip = entry.tip?.trim() || undefined;
    const editions = entry.editions?.trim() || undefined;
    const guess = entry.status === "ai-guess";
    const unchecked = entry.status === "ai-unreviewed";
    const words = [base.title, base.plain, ...(entry.words ?? [])].join(" ");
    return { title, plain, topic, known: true, words, ...(steps.length ? { steps } : {}), ...(tip ? { tip } : {}), ...(editions ? { editions } : {}), ...(guess ? { guess } : {}), ...(unchecked ? { unchecked } : {}) };
  }
  return explain(b);
}

/** The extra lines shown under an explanation: "Then: a → b → c" and "Tip: ...". Empty when there are none. */
export function moreLines(ex: Explained): string[] {
  const out: string[] = [];
  if (ex.steps?.length) out.push(`Then: ${ex.steps.map((x) => x.replace(/\.$/, "")).join(" → ")}`);
  if (ex.tip) out.push(`Tip: ${ex.tip}`);
  if (ex.editions && /not LT/i.test(ex.editions)) out.push("Only in full AutoCAD, not AutoCAD LT.");
  if (ex.guess) out.push("Best guess from the menu name, not from the app's help.");
  else if (ex.unchecked) out.push("Written from the app's help, not yet double-checked.");
  return out;
}
