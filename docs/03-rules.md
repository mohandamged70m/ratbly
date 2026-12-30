# Behavior rules

## XP (agreed)
| Size | XP |
|---|---|
| Tiny | 5 |
| Normal | 15 |
| Big | 40 |

- The values are editable in settings.
- XP and levels never reset.
- Entries in sections that count for progress give XP when marked done.

## Streak (agreed)
- A day is zero only if **nothing** was completed. One tiny action keeps the streak.
- A zero day loses the streak and nothing else.
- 1 rest day a week; it can be turned off.
- The weekly publishing target is editable. No fixed number.

## Unfinished tasks (agreed)
The next morning, ask for each one: **today**, **later** or **delete**.

## Rewards (proposed)
The owner may set their own rewards for milestones, such as "20 videos = new gear".

## Implementation rules (proposed)
- Store XP as a ledger of events. Unticking a task reverses its event, so ticking twice never pays twice.
- A day runs from local midnight to midnight.
- A rest day is applied automatically to the first missed day of the week. It keeps the streak but does not add to it.
- Today does not break the streak until it has ended.
- Changing XP values affects new events only.
- Deleting a finished task later does not remove it from history.
- The app may be closed for days. Recalculate streak and unfinished tasks on every start.
