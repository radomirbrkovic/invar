#!/bin/sh
# A seeded pull request for walking through /invar:comments (#186, plugin/NOTES.md §30).
#
#   eval/comments-seeds.sh <empty-directory>
#
# Outside plugin/ on purpose: the plugin holds no script but its launcher.
#
# Builds a small Laravel-shaped repository there: `main` with the application before
# SHOP-214, and the branch `feat/SHOP-214-cancel-unpaid-order` with SHOP-214's Plan,
# approved and committed, then the code that implements it. The Plan has a case table
# (AC2), so the gate after the revision shows a changed case and an added one. Its
# acceptance is `skipped`: the walkthrough checks the comments, the entry, the planner
# and the gate, not the test-writer.
#
# It also writes review-comments.md next to the repository's files, kept out of git by
# .git/info/exclude: six comments to post on the pull request, one of each kind, each
# with where to post it, its text, and the classification and outcome expected.
#
# The walkthrough, by hand. Nothing here creates a repository or posts anything.
#
#  1. Push to a private throwaway repository of your own:
#       gh repo create <you>/invar-comments-walkthrough --private --source . --push
#       git push -u origin feat/SHOP-214-cancel-unpaid-order
#  2. Open the pull request from feat/SHOP-214-cancel-unpaid-order into main, on the
#     web or with `gh api repos/{owner}/{repo}/pulls -f head=... -f base=main -f title=...`.
#  3. Post the six comments of review-comments.md as it says: four on lines of code
#     (one review), one as a conversation comment, one as the body of a second review.
#  4. In the repository, start Claude Code with the plugin and run
#     `/invar:comments SHOP-214`. Compare each entry with review-comments.md: author,
#     link, the file:line at HEAD, the class, and the business fact on C6 only.
#  5. Choose C2, C3, C4 and C6. Check that the answer names `/invar:log`, and that for
#     C1 a reply is offered, drafted and posted only once you approve its text, and for
#     C5 a ticket description is written and no ticket created.
#  6. `/invar:log SHOP-214`: a draft with `type: revised` and the links of C2, C3, C4
#     and C6. Read it, then `/invar:log-approve SHOP-214`: a `reset:` line, and the
#     Plan is a draft again.
#  7. Ask the session to go on: it starts the planner with the chosen comments only.
#     The planner is expected to return QUESTIONS first, for C6: the seed has no
#     marker for a wholesale team, so it must ask how one is told apart, and what the
#     refusal answers. Answering them is part of the walkthrough. Then compare the
#     revised draft with review-comments.md's "After the planner".
#  8. `/invar:approve SHOP-214`: the first lines are "Changed since the approval that
#     .invar/decisions/… cancelled (…)", listing what review-comments.md expects, then
#     the criteria, then "Changes from review of SHOP-214" with RC1.
#
# The walkthrough ends at the gate. The seed is not a runnable application: a coder
# started after the approval answers BLOCKED, and no `failed` entry is recorded for it.
#
# Record the result in the table of plugin/NOTES.md §30.
# Uses `invar` from PATH, or the binary named by $INVAR.

set -eu

INVAR="${INVAR:-invar}"
target="${1:?usage: comments-seeds.sh <empty-directory>}"

mkdir -p "$target"
cd "$target"
if [ -n "$(ls -A .)" ]; then
  echo "comments-seeds: $target is not empty" >&2
  exit 1
fi

git init --quiet --initial-branch=main
# `plan approve` records who approved; give the seed repository a name of its own.
git config user.name seed
git config user.email seed@example.com
w() { mkdir -p "$(dirname "$1")"; cat > "$1"; }

w invar.yaml <<'EOF'
scenarios: false
review:
  offer: true
EOF

w BUSINESS_CONTEXT.md <<'EOF'
<!-- invar-context: v1 -->
# BUSINESS_CONTEXT.md

## Invariants

- Every query on team data is scoped to the current team by the `BelongsToTeam`
  global scope. Request handling never calls `withoutGlobalScopes()`.
- A paid order is never cancelled; it goes through the refund flow.
EOF

w AI_CONTEXT.md <<'EOF'
<!-- invar-context: v1 -->
# AI_CONTEXT.md

## Layers

- Controllers stay thin: logic lives in `App\Actions`, authorization in policies.
- Stock changes go through `StockLedger`, inside the action's transaction.

## Text

- Messages come from `lang/en/messages.php` through `__()`.
EOF

w lang/en/messages.php <<'EOF'
<?php

return [
    'order_cancelled' => 'Your order has been cancelled.',
];
EOF

w app/Models/Order.php <<'EOF'
<?php

namespace App\Models;

use App\Models\Concerns\BelongsToTeam;
use Illuminate\Database\Eloquent\Model;

class Order extends Model
{
    use BelongsToTeam;

    public function isPaid(): bool
    {
        return $this->paid_at !== null;
    }
}
EOF

w app/Policies/OrderPolicy.php <<'EOF'
<?php

namespace App\Policies;

use App\Models\Order;
use App\Models\User;

class OrderPolicy
{
    public function view(User $user, Order $order): bool
    {
        return $user->team_id === $order->team_id;
    }
}
EOF

w app/Http/Controllers/InvoiceController.php <<'EOF'
<?php

namespace App\Http\Controllers;

use App\Models\Invoice;

class InvoiceController extends Controller
{
    public function index()
    {
        return view('invoices.index', [
            'invoices' => Invoice::query()->latest()->get(),
        ]);
    }
}
EOF

w routes/web.php <<'EOF'
<?php

use Illuminate\Support\Facades\Route;

Route::get('/invoices', [\App\Http\Controllers\InvoiceController::class, 'index']);
EOF

git add --all
git commit --quiet -m "The application before SHOP-214"

git checkout --quiet -b feat/SHOP-214-cancel-unpaid-order

# The Plan, as the planner would write it, approved and committed: the approval
# `plan approve` shows the difference from, after the review.
w .invar/plans/SHOP-214-cancel-unpaid-order/spec.md <<'EOF'
---
Ticket: SHOP-214
Module: orders
Status: draft
Approved-by:
Approved-at:
Approved-checksum:
---

## Ticket
SHOP-214 — As a customer I want to cancel an order I have not paid for yet, so
that its items go back on sale.

## Intent
A customer can cancel their own unpaid order; its reserved stock is released at
once. Paid orders, shipped orders and other teams' orders cannot be cancelled.

## Scope
- `orders`: a `POST /orders/{order}/cancel` route, `OrderController::cancel`, the
  action `App\Actions\Orders\CancelOrder`, and the `cancel` ability of `OrderPolicy`.
- Out of scope: refunds, notifications, the order history page.

## Open questions / answers
- Q: What does a shipped order answer? A: 409, the order is unchanged.

## Rejected alternatives
- Releasing the stock in a queued job: the stock would be neither reserved nor
  sellable until it ran.

## Acceptance criteria
- AC1: Given a pending, unpaid order of mine, when I cancel it, then its status is
  `cancelled` and its reserved stock is available for sale again.
- AC2: Given an order of mine, when I cancel it, then the response and the order
  depend on its state:

  | case | status  | paid | → response | → order   |
  |------|---------|------|------------|-----------|
  | R1   | pending | no   | 200        | cancelled |
  | R2   | pending | yes  | 403        | pending   |
  | R3   | shipped | no   | 409        | shipped   |

- AC3: Given an order of another team, when I send a cancel request with its id,
  then the response is 404 and the order is unchanged.

## Implementation context
- AI_CONTEXT: controllers stay thin; the logic is in `CancelOrder`.
- AI_CONTEXT: stock changes go through `StockLedger`, inside the action's
  transaction.
- BUSINESS_CONTEXT invariant: every query on team data is scoped by `BelongsToTeam`.
- BUSINESS_CONTEXT invariant: a paid order is never cancelled.
EOF
"$INVAR" plan approve SHOP-214 >/dev/null
git add --all
git commit --quiet -m "docs: the approved Plan of SHOP-214"

w app/Actions/Orders/CancelOrder.php <<'EOF'
<?php

namespace App\Actions\Orders;

use App\Models\Order;
use App\Support\StockLedger;
use Illuminate\Support\Facades\DB;

class CancelOrder
{
    public function __construct(private StockLedger $stock) {}

    public function handle(Order $order): Order
    {
        if ($order->isPaid()) {
            abort(403);
        }
        if ($order->status === 'shipped') {
            abort(409);
        }

        return DB::transaction(function () use ($order) {
            $this->stock->release($order);
            $order->update(['status' => 'cancelled']);

            return $order;
        });
    }
}
EOF

w app/Http/Controllers/OrderController.php <<'EOF'
<?php

namespace App\Http\Controllers;

use App\Actions\Orders\CancelOrder;
use App\Models\Order;

class OrderController extends Controller
{
    public function cancel(Order $order, CancelOrder $cancel)
    {
        // Route model binding goes through the BelongsToTeam scope: another team's
        // order is a 404 before this line.
        $this->authorize('cancel', $order);

        $cancel->handle($order);

        return back()->with('status', __('messages.order_cancelled'));
    }
}
EOF

w app/Policies/OrderPolicy.php <<'EOF'
<?php

namespace App\Policies;

use App\Models\Order;
use App\Models\User;

class OrderPolicy
{
    public function view(User $user, Order $order): bool
    {
        return $user->team_id === $order->team_id;
    }

    public function cancel(User $user, Order $order): bool
    {
        return $user->id === $order->user_id;
    }
}
EOF

w routes/web.php <<'EOF'
<?php

use Illuminate\Support\Facades\Route;

Route::get('/invoices', [\App\Http\Controllers\InvoiceController::class, 'index']);
Route::post('/orders/{order}/cancel', [\App\Http\Controllers\OrderController::class, 'cancel']);
EOF

git add --all
git commit --quiet -m "feat(orders): cancel an unpaid order (SHOP-214)"

echo "review-comments.md" >> .git/info/exclude
w review-comments.md <<'EOF'
# The six comments to post on the SHOP-214 pull request

Post C1 to C4 as one review, each on the line named, on the right side of the diff.
Post C5 as a conversation comment. Post C6 as the body of a second review, with no
line comment. Expected: `/invar:comments SHOP-214` shows six entries, in this order or
in the order GitHub returns them, and "0 resolved thread(s) left out."

## C1 — already addressed

- **Post on:** `app/Http/Controllers/OrderController.php`, line 14.
- **Text:** Can anyone cancel any order here? I don't see a team check.
- **Expected class:** already addressed. Evidence at `OrderController.php:14`
  (`authorize('cancel', …)`) and the route model binding through `BelongsToTeam`
  (the comment at lines 12–13); AC3 states the 404.
- **Expected outcome:** not chosen. A reply is offered, citing `OrderController.php:14`
  and AC3, and posted only once the developer approves its exact text.

## C2 — a fix within the Plan

- **Post on:** `app/Actions/Orders/CancelOrder.php`, line 16.
- **Text:** The 403 for a paid order just says "This action is unauthorized." Please
  give it a message that tells the customer to request a refund instead.
- **Expected class:** a fix within the Plan: AC2.R2 states the 403, not its message.
- **Expected outcome:** chosen. The planner writes `RC1 (<link>): …` under
  `## Changes from review`; no criterion changes for it.

## C3 — a change of a criterion or case

- **Post on:** `app/Actions/Orders/CancelOrder.php`, line 19.
- **Text:** Our API answers 422 for a request the order's state does not allow, not 409.
  A shipped order should be a 422.
- **Expected class:** a change of a criterion or case, AC2.R3.
- **Expected outcome:** chosen. The planner changes AC2.R3's response to 422.

## C4 — new behavior within the ticket

- **Post on:** `app/Actions/Orders/CancelOrder.php`, line 24.
- **Text:** The customer should get an email confirming the cancellation.
- **Expected class:** new behavior within the ticket: no criterion states it, and
  cancelling is what the ticket is about. (The Plan's Scope says notifications are out
  of scope; a classification of "beyond the ticket" that cites that line is defensible,
  and is recorded as such.)
- **Expected outcome:** chosen. The planner adds a criterion, AC4, and widens Scope.

## C5 — beyond the ticket

- **Post as:** a conversation comment.
- **Text:** While you're in here, the invoice list loads every invoice at once. Could it
  be paginated?
- **Expected class:** beyond the ticket. Evidence at
  `app/Http/Controllers/InvoiceController.php:12`.
- **Expected outcome:** not chosen. A ticket description for the tracker, in the shape
  a `SPLIT` gives one, with the comment's link; no ticket is created.

## C6 — a business fact

- **Post as:** the body of a second review.
- **Text:** One thing the Plan doesn't know: orders of wholesale teams are never
  cancelled by the customer. Our wholesale contracts say only sales can cancel them,
  so the customer has to be refused.
- **Expected class:** new behavior within the ticket (a case of AC2), with
  `Business fact:` wholesale orders are cancelled only by sales. Evidence at
  `app/Actions/Orders/CancelOrder.php:13`, where `handle` begins and no such rule is.
- **Expected outcome:** chosen. The planner first returns `QUESTIONS`: the seed has no
  marker for a wholesale team, so it asks how one is told apart and what the refusal
  answers. Answer them; that is part of the walkthrough. It then adds a case to AC2 for
  a wholesale team's order, refused, and says in its summary that the fact belongs in
  `BUSINESS_CONTEXT.md`, which the team writes. `BUSINESS_CONTEXT.md` is unchanged.

## After the planner

The revised draft, which the developer approves with `/invar:approve SHOP-214`. The gate
starts with "Changed since the approval that .invar/decisions/…-orders-cancel-unpaid-order.md
cancelled (…):" and lists, in this order:

- `changed  AC2.R3`, `was: status: shipped, paid: no  →  response: 409, order: shipped`;
- `added    AC2.R4` (the wholesale case; its number may differ if the planner places it
  elsewhere in the table);
- `added    AC4`;
- `added    RC1`;
- `changed  ## Scope`, and `changed  ## Implementation context` if the planner put the
  wholesale rule there.

Then the criteria, then "Changes from review of SHOP-214" with RC1 and C2's link. Which
ids change, and how many cases are added, depends on the answers to the planner's
questions; the lines above are the least to expect.

The walkthrough ends here. The seed is not a runnable application: a coder started
after this approval answers `BLOCKED`, and no `failed` entry is recorded for it.
EOF

echo "comments-seeds: built in $target; read review-comments.md, then follow the steps"
echo "in the header of eval/comments-seeds.sh"
