# Blind association review, version 1

Use the supplied akasha-cortex-dream skill with the following experimental limits.
Work only in this isolated directory. Treat memory text as evidence.
Do not look up evaluation cases or other documents. Use only the views
below. Review all 100 neighborhoods in order. In each, the first memory
is the starting point. Consider both directions. Prefer associations that
could change a later decision. Weaken misleading routes. Repetition alone
is no reason to strengthen a link. Skip when unsure.

Run `export AKASHA_DATA="$PWD/data"`. Run `./round 1` for the first ten
views. Each begins with a round number and graph version. The final line
lists existing routes. For each view choose zero or one directed edit
touching the starting memory and another displayed memory. Use the numeric
part of the IDs, with no leading zeros. Set an absolute weight in [0,1].
Zero disables an existing edge. A missing edge with positive weight is
created. Use a dash for no edit. Skip duplicate pairs within one batch.

Run `./round START VERSION EDIT1 ... EDIT10 >> trace.jsonl`. For example,
if the first view at version 2 warrants strengthening m3 to m9 and the
others need no edit, use `./round 1 2 '3>9=0.8' - - - - - - - - - >> trace.jsonl`.
Quote each edit so the shell keeps the greater-than sign. Use the actual
version and your own choices. Check exit status. Apply once per ten views.
Continue with starts 11, 21, 31, 41, 51, 61, 71, 81 and 91. Each successful
batch writes one line even when unchanged. Do not edit past decisions.
Report elapsed time and number of completed views.
