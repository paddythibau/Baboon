The **AI Objectives** tab on a Halo 3, ODST or Halo: Reach scenario's page edits the scenario's AI objectives and their tasks, as Sapien's objectives window does. The level view's **AI Objectives window** edits the same objectives beside the 3D view (its **Hierarchy** picks one).

## The page

- **Objectives**, on the left, lists the scenario's objectives with each one's task count. Halo: Reach sorts them into folders; click a folder to show or hide its objectives. **New Objective** (and **New Folder** where the game has folders) are in its header; right-click an objective to duplicate, copy, paste or delete it. The button at the header's right folds the list away, giving the table its room.
- **Objective**, at the top of the middle, holds the picked objective's **Objective Name** (type a new name and press Enter or click away to rename it; Escape or a name another objective uses keeps the old one), its **Zone** (the zone its tasks' areas come from; changing it empties those areas, as Sapien does) and, in Reach, its **Folder**.
- The **task table** fills the rest of the middle, with its toolbar above it and its footer below.
- **Task**, on the right, shows every field of the selected task, its Conditions script first.

## The task table

Each row is a task, nested under its parent. A parent's chevron shows or hides its children. The number before each name is its priority. Rows are banded, every other one down the whole table. A disabled task is red and a task that latches on (L+) is tinted green; a gate task shows G in its Flags column.

- **Select**: click a task; Ctrl+click or Shift+click to select more. Click an empty part of the table, or press Escape, to select none.
- **Rename**: click the selected task's name again, double-click it, or press F2.
- **Move**: drag a task between rows to put it there, or onto a row to make it that task's child. Ctrl+arrow keys move the selected task.
- **Priorities**: the coloured blocks left of the names are Sapien's priority blocks, a column per level of nesting. Tasks sharing a block share a priority. Click the gap between two blocks to join them, or the gap through one block to split it.
- **Conditions**: click a task's Conditions box to edit its activation script in a larger box. Enter or a click outside keeps it (saved uncompiled, as Sapien saves an edit), Escape cancels.
- **Right-click** a task for its menu: Insert Task Above or Below, Add Child Task, Paste, Cut (Ctrl+X), Copy, Duplicate, Delete, Rename, and Expand All or Collapse All. Right-clicking a task outside the selection selects it alone; inside it, the menu acts on the whole selection.
- **Columns**: drag the dividers after **Task** and **Conditions** in the header to resize them; double-click a divider for the column's usual width. The header stays in place as the rows scroll.

## Toolbar and footer

The toolbar holds **Add Task** (or **Duplicate** with tasks selected, Ctrl+D), **Add Child**, **Delete**, **Copy** (Ctrl+C) and **Paste** (Ctrl+V); copied tasks paste below the selected task, into any objective of the same scenario. **Scroll to Top** is at its right.

The footer's **About** button opens this page. Beside it are how many tasks the objective has, how many are selected and how many are copied, and **Scroll to Bottom** is at its right. Hovering a gap between priority blocks tells you here what a click on it does. Only the table scrolls; the footer stays at the foot of the page.
