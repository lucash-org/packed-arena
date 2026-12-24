import importlib.metadata
import os
import platform
from pathlib import Path

import packed_arena
from packed_arena import Terms

version = importlib.metadata.version("packed-arena")
assert version == os.environ["EXPECTED_VERSION"], version
assert not Path(packed_arena.__file__).is_relative_to(Path(__file__).resolve().parents[3])

for compact in (False, True):
    with Terms(max_terms=10_000, compact=compact) as arena:
        domain = arena.opaque(42)
        body = arena.variable(0)
        abstraction = arena.lambda_(domain, body)
        assert arena[abstraction].free_depth == 0

        application = arena.application(body, domain)
        lifted = arena.lift(application, amount=2, fuel=100)
        assert arena[arena[lifted.term].fields[0]].fields[0] == 2
        assert lifted.remaining_fuel < 100

        replaced = arena.substitute(application, replacement=domain, fuel=100)
        assert arena[replaced.term].fields == (domain, domain, 0)
        assert arena[application].fields == (body, domain, 0)

print(f"packed-arena {version} passed on Python {platform.python_version()} {platform.platform()}")
