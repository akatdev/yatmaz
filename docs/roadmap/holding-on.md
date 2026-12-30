# Getting up while holding on

## Goal

A hand on a rail, a crate or a wall should help a body up, above all an old, heavy or drunk one.

## Today

`World::helps_itself` lets the hands look for known things after a try has failed, `World::seeks_support` from the first try on. A palm can push and lean, only a rail can be pulled. It works, but it does not help yet: of 72 falls beside a rail or a pole, with the hands looking for it from the first try, 22 ended on the feet after 16 seconds. In an earlier measurement of 186 falls the normal body got up 136 times with things around it and 140 times without. That is why both are off by default.

## Known flaws

- The hand takes hold while the feet are still far from under the weight, and pulls the body off them.
- It holds on to its first place, though a higher one would be better a moment later.

## Steps

1. Record falls beside a rail and sort the failures by what was lost first: the hand, the feet or the direction.
2. Choose the place by where the body will be when it stands, not by what is near now.
3. Let the network feel and use the hands. The inputs exist (`Holds::sense`), but it was never trained with things around it.

## Done when

With a rail beside them, more bodies get up than without, over at least 186 falls each for the normal, the old and the heaviest one.
