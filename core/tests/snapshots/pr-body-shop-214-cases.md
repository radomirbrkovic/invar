# SHOP-214

Approved by rade on 2026-10-05.

**No acceptance tests:** this ticket was approved before invar recorded that decision, which counts as without them.

## Intent

Let customers cancel their own unpaid orders from the order page. Cancelling
releases the reserved stock and keeps the order in the history as
`cancelled`.

## Scope

Backend: `App\Actions\Orders\CancelOrder`, `OrderPolicy::cancel`, the route
`POST /orders/{order}/cancel` and its controller method. Frontend: a Cancel
button on `resources/js/Pages/Orders/Show.vue`, shown only for cancellable
orders. Out of scope: refunds, cancellation by staff, e-mail notifications.

## Open questions / answers

- Q: Can an order be cancelled once it has been paid? A: No. Only `pending`,
  unpaid orders; paid orders go through the refund flow.
- Q: And a shipped order? A: Refused with 409; it is past cancelling.

## Rejected alternatives

- Soft-deleting the order: removes it from the customer's history and from
  reporting.

## Acceptance criteria

- AC1: Given an order, when someone cancels it, then the response and the
  stock depend on the order's state and on who asks:

  | case | status  | paid | actor      | → response | → stock   |
  |------|---------|------|------------|------------|-----------|
  | R1   | pending | no   | owner      | 200        | released  |
  | R2   | pending | yes  | owner      | 403        | unchanged |
  | R3   | pending | no   | other team | 404        | unchanged |
  | R4   | shipped | no   | owner      | 409        | unchanged |

- AC2: Given an order of mine, when I cancel it, then its status changes only
  as drawn:

  ```mermaid
  stateDiagram-v2
      [*] --> pending
      pending --> cancelled: T1 cancel, unpaid
      pending --> pending: T2 cancel refused, paid
      shipped --> shipped: T3 cancel refused
  ```

- AC3: Given an order I cancelled, when I open my order history, then it is
  listed with status `cancelled`.

## Implementation context

- AI_CONTEXT: controllers stay thin — the change lives in
  `App\Actions\Orders\CancelOrder`, and authorization goes through
  `OrderPolicy`, never through inline checks
- BUSINESS_CONTEXT invariant: every query on team data is scoped to the
  current team by the `BelongsToTeam` global scope; request handling never
  calls `withoutGlobalScopes()`
