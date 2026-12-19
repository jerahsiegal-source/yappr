# Why the paired benchmark has not been run on 775dcb7

Checked 2026-12-18 about 07:55 to 08:05 local, about one day after the last boot.

| Reading | Value |
|---|---|
| RAM total / free | 31.7 GB / 0.2 GB |
| Committed | 46.4 of 60.1 GB |
| Private memory of all running processes | 9.0 GB |
| Process objects held by Windows | 358,394 |
| Processes actually running | 291 |

Counters: Win32_PerfRawData_PerfOS_Objects and Win32_PerfRawData_PerfOS_Memory.

Test: 100 short `whoami.exe` runs raised the process-object count from 358,398 to 358,738, and it did not fall after 5 s. Other programs were also starting and exiting, so not all 340 are from the test.

* Observed: exited processes are not released, and about 20 GB of RAM belongs to no running process.
* Inferred: the leftover records hold that memory (about 55 KB each). The component keeping them was not identified.
* Every program start adds to it, including builds and tests from this run and any other experiment.
* Only a restart of Windows is expected to clear it. It was not restarted, because that would end the owner's apps and the other runs.

With no free RAM, Windows pages and compresses memory constantly. The quiet check waited 50 minutes and never saw CPU below 35%. Timings taken in that state would not be a fair comparison, so none were taken.
