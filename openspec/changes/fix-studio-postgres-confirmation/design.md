## Decisions
Use the existing blocking worker boundary around the shared live binding computation. Preserve caller, request, profiles and generation in the binding. Keep ticket consumption after successful resolution. Check the rejection path without invoking a model.
