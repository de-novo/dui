"""Every case of the host, by list."""
from cases_buttons import BUTTONS
from cases_choices import CHOICES
from cases_desktop import DESKTOP
from cases_dialogs import DIALOGS
from cases_fields import FIELDS
from cases_lists import LISTS
from cases_models import MODELS
from cases_options import OPTIONS
from cases_panes import PANES
from cases_ranges import RANGES
from cases_shown import SHOWN

SPECS = [*BUTTONS, *CHOICES, *FIELDS, *RANGES, *LISTS, *PANES]
# The options, the dialogs, the lists of a model and what shows for a while and what the desktop fills are drawn by runs of their own (`--list options`).
LISTED = {"controls": SPECS, "options": OPTIONS, "dialogs": DIALOGS, "models": MODELS, "shown": SHOWN, "desktop": DESKTOP}
IDS = [one.case_id(states) for one in [*SPECS, *OPTIONS, *DIALOGS, *MODELS, *SHOWN, *DESKTOP] for states in one.states]
assert len(IDS) == len(set(IDS)), "two cases share a name"
