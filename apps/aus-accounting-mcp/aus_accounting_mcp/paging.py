# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""One search page shape for every paginated tool."""

from __future__ import annotations

from typing import TypedDict

BOUNDARY_NOTICE = (
    "More matches remain, but continuing past 10000 results is not supported: "
    "narrow the query and search again."
)


class Page[T](TypedDict):
    matches: list[T]
    has_more: bool
    next_offset: int | None


def page[T](
    matches: list[T], end: int, total: int, *, notice: str, max_offset: int,
) -> tuple[Page[T], str]:
    """One search page, emitting a continuation offset only when it is accepted back.

    Emitting an offset the tool refuses would strand the caller, so past
    ``max_offset`` the page says what to do instead of returning a value that
    cannot be passed back.
    """
    result: Page[T] = {"matches": matches, "has_more": total > end, "next_offset": None}
    if result["has_more"]:
        if end > max_offset:
            notice += " " + BOUNDARY_NOTICE
        else:
            result["next_offset"] = end
    return result, notice
