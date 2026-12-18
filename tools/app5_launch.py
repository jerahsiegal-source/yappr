"""Verify the installer's default launch under the outer probe Job Object."""
from pathlib import Path
import os
import subprocess
import time
import json

root = Path(os.environ["YAPPR_DATA_DIR"])
import hashlib
os.environ["YAPPR_TEST_VAULT"] = "YapprFixture-" + hashlib.sha1(str(root.resolve()).lower().encode()).hexdigest()[:10]
root.mkdir()
install = root / "package"
env = dict(os.environ, YAPPR_INSTALL_DIR=str(install), YAPPR_RUN_FILE=str(root/"run"),
           YAPPR_START_MENU=str(root/"menu"), YAPPR_UPDATE_RELEASES_URL=Path("target/latest.json").resolve().as_uri())
(root/".onboarded").touch()
(root/"settings.json").write_text(json.dumps(dict(meetings_dir=str(root/"Meetings"))))
subprocess.run(["powershell","-NoProfile","-ExecutionPolicy","Bypass","-File","install.ps1",
                "-Channel","off"],env=env,check=True,stdout=subprocess.PIPE)
deadline = time.monotonic()+30
while time.monotonic()<deadline:
    if (root/"yappr.log").exists() and "Yappr started" in (root/"yappr.log").read_text():
        assert (root/"menu/Yappr.lnk").is_file()
        print("PASS installer launched Yappr without NoStart, start logged in isolated profile")
        break
    time.sleep(.2)
else:
    raise TimeoutError("installer did not launch")
