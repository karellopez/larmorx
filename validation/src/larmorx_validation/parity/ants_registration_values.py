# SPDX-License-Identifier: Apache-2.0
"""antsRegistration's values and names that no case of :mod:`ants_registration` gives, found by the
completeness table (2026-12-24): small registrations, a record of their own, compared as that suite
compares (every line printed, every file, byte for byte)."""

from __future__ import annotations

from dataclasses import replace

from larmorx_validation.parity import ants_registration as registration
from larmorx_validation.parity.harness import Case, Suite, in_tier


def cases_for(tier: str) -> list[Case]:
    cases = registration.value_cases()
    return [Case(c.id, c.category, c.description, c) for c in cases if in_tier(c.tier, tier)]


def suite() -> Suite:
    return replace(
        registration.suite(),
        name="ants-registration-values",
        title="antsRegistration: the values and names the help and the source know",
        cases=cases_for,
    )


__all__ = ["suite"]
