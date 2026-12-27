# An icon button answers in all the room it has

An icon button used to take the pointer in a square little larger than its
icon. People missed it. The icon keeps its size; the button now fills the
room up to the next thing that can be clicked, or to the pane's edge, and its
hover fill shows that room.

- **Side by side, never on top of each other.** GPUI gives a click to every
  plain element under the pointer, not only to the top one. Two buttons whose
  areas overlap would both act. A bar's buttons are cells with no gap between
  them; a lone button grows by at most half the gap to its neighbour.
- **To the edge.** The first and last button of a bar reach the pane's edge,
  where the pointer stops by itself. In the Floating layout they stay 4 points
  in where a card's round corner would cut the fill.
- **Nothing moves.** The room comes from padding and gaps that were there
  before, so icons, text and bar heights stay where they were.

The sizes are in `src/ui/wide_button.rs`:

| Helper | For |
| --- | --- |
| `bar_cell(width)` | a button in a bar that stretches its row |
| `bar_cell_slot()` | the box around a menu button in such a bar |
| `reach(edge, x, y)` | a lone button: `x` and `y` more on each side |
| `room(edge, [top, right, bottom, left])` | a button whose sides have different room: half the gap towards a control, all the padding towards an edge |
| `fill_room(..)` with `trigger_style(room_slot(..))` | the same for a button that opens a menu |
| `OxiApp::composer_cell()` | the message box's row, with `first()` and `last()` |
| `OxiApp::search_line()` | what stands on the search field's line |

Two places have a rule of their own. A dialog's ✕ fills the dialog's corner
(`third_party/gpui-component/src/dialog/dialog.rs`). The media viewer's
arrows answer in a lane along the side of the picture, and the lane stops
under the top bar. Round buttons with a fill of their own (jump to the last
message, the story viewer's and the call window's) keep the shape they show.

A new icon button uses one of them. The tests in `wide_button_tests.rs` lay
the bars out in both layouts and both densities and check that neighbours
touch and never overlap.
