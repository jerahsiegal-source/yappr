import sys

if "--selfcheck" in sys.argv[1:]:  # the old update helper runs this before switching over
    from . import bridge  # noqa: F401  (imports cleanly = this version can run)

    print("selfcheck ok")
    sys.exit(0)

from .bridge import main

sys.exit(main())
