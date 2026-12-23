"""Every case of the host, by theme."""
from cases_buttons import BUTTONS
from cases_choices import CHOICES
from cases_fields import FIELDS
from cases_lists import LISTS
from cases_panes import PANES
from cases_ranges import RANGES

SPECS = [*BUTTONS, *CHOICES, *FIELDS, *RANGES, *LISTS, *PANES]
IDS = [one.case_id(states) for one in SPECS for states in one.states]
assert len(IDS) == len(set(IDS)), "two cases share a name"
