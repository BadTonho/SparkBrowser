# Spark 0.2.1

## Fixes

- Fixed Spark closing without any trace when started with an invalid `--profile`, `--erase-profile` or private window argument: it now writes the reason to the error log and exits.
- Fixed freeze warnings in the error log that said nothing about what the app was doing when the interface stopped answering right after start-up: they now list the steps of start-up and the loading of the interface, and say so when it froze before its first command.
