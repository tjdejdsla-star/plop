# How an order flows

What happens, and when, from the first tap to the hand-over. If you are new here, read it once from top to bottom.

## At a glance

```flow
Order: the customer fills the basket -> Check: stock and time -> Bake: the list at 6 am -> Hand over: ask for the number
  - Out of stock | Say so right away
  - Less than 30 minutes to closing | Offer tomorrow's times
```

- Only orders placed before 8 pm go on the next morning's list.
- Same-day orders come from what is already baked.
- **Customers can cancel up to three hours before pick-up.**

## What happens when

| When | Who | What | Where to look | If it gets stuck | Takes |
|---|---|---|---|---|---|
| 20:00 the day before | plop | Closes orders and makes the morning list | Order list | Make it again by hand | 1 min |
| 06:00 | Baker | Takes out dough as listed | The sheet on the wall | Trust the list | 2 hours |
| 08:30 | Packer | Puts a label on each bag | Label printer | Turn it off and on | 30 min |
| 09:00–19:30 | Counter | Hands over by number | Counter screen | Look up the name | 1 min |
| 19:30 | Counter | Notes what was left | Order list | Keep until the next morning | 5 min |

## Making the list by hand

```bash
# make tomorrow's list again
npm run list -- --day tomorrow

# and print it in one go
npm run list -- --day tomorrow --print
```

Names and prices live only in `menu.json`. One item looks like this.

```json
{
  "id": "fig-scone",
  "name": "Fig scone",
  "price": 3800,
  "days": ["Tue", "Thu", "Sat"]
}
```

## The three most common questions

1. **"Can I change the time?"** Tap the name in the order list and change it. The label changes too.
2. **"I ordered twice."** Delete the later one. The first may already be on the list.
3. **"The price is different."** The price on the day of the order counts, not the pick-up day.

> These times are for autumn and winter. In summer, baking starts an hour earlier.
