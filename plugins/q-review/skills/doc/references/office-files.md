# Reading Office files

Used when a document under review, its requirement or its source is `.xlsx`, `.xlsm`, `.docx` or `.pptx`. The Read tool refuses `.xlsx`; a review of a file nobody read is invented.

## How to read, in this order

1. `q review doc-scan FILE --text`: every line of text with its place (`sheet!cell`, paragraph, slide and shape). It takes `.docx`, `.pptx`, `.xlsx` and `.xlsm`. For a long file add `--full NEWFILE` in the output folder and read that file in parts. A formula cell that says `no stored result` was never calculated: the value is unknown, not zero.
2. A document tool or skill the session offers.
3. A CSV, text or PDF copy from the user.
4. The XML inside the file. Office files are zip archives: unpack a copy in the output folder and read `xl/workbook.xml`, `xl/sharedStrings.xml`, `xl/worksheets/*`, `xl/drawings/*`, `xl/comments*`; for Word `word/document.xml` and `word/comments.xml`; for PowerPoint `ppt/slides/*` and `ppt/notesSlides/*`.

None works: list the file under "Not reviewed, with reason" and ask for a PDF or CSV copy.

## What a plain dump can hide

Excel design documents (方眼紙 style above all) carry meaning outside the cell text. Look for each item, or list it under "Not reviewed, with reason":

- text inside shapes, arrows and pictures (flow charts drawn on the sheet);
- cell comments and notes;
- hidden sheets, rows and columns, and rows hidden by a filter;
- merged cells: the value belongs to the whole block, only the first cell holds it;
- struck-through text: withdrawn, not part of the design; quote it as withdrawn;
- meaning carried by colour alone (a yellow row, a red cell): ask what it means;
- formulas with a stored result older than their inputs.

In Word also: tracked changes, comments, text boxes, headers and footers. In PowerPoint also: speaker notes, hidden slides, text inside grouped shapes.

## Citing the place

| File | Location in the report |
|---|---|
| Excel | `DD.xlsx > "Edit spec" > C12` |
| Word | `BD.docx > §3.2 > para 4` |
| PowerPoint | `deck.pptx > slide 7 > shape 4` |
| PDF | `BD.pdf p.7` |
