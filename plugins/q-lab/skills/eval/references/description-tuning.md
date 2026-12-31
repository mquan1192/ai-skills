# Tuning a description

The `description` decides whether the model calls a skill. This is a loop with a hold-out, so a better score means a better description and not a memorised test.

1. **Baseline.** `validate`, then `plan` and `run` on all cases of the skill with `--runs 3`; `score`. Write the pass rate per language.
2. **Split.** The tool splits cases by a hash of the id: about 60 % `--part train`, 40 % `--part test`. The split is stable; do not move cases between parts to fix a score.
3. **Read the failures on `train` only.** Two kinds: the skill was not called (description too narrow, key words missing, the user's own words absent) or it was called for a near miss (description too broad, no "Not for ..." sentence).
4. **Change the description**, one idea per round:
   - state what the skill does and when to use it; never the steps;
   - put the main key words first, in each language part; add words users really type;
   - add one sentence that excludes the task most easily confused with this one;
   - stay under the project's description cap.
5. **Run `train` again**, then `test`. Keep the change only if `test` does not get worse; `q lab score-pair OLD.jsonl NEW.jsonl` lists the cases that changed and says whether that is more than chance.
6. **Stop** after 5 rounds, or when `train` and `test` both reach the target (default 0.8), or when two rounds in a row change nothing. Report the best description, the scores before and after on both parts, and the cases that still fail.

Never edit a case to make it pass. A case that is wrong (the request does not need the skill, or is not realistic) is fixed by the user, and the baseline is then run again.

Cost: each round is `cases x runs` model runs. Show the estimate of `plan` before each `run` and get the user's yes.
