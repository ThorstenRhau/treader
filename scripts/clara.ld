/* The loader of the Kobo reads both tables as one, so they must be neighbours.
   See "Loader problem" in docs/devices.md. */
SECTIONS { .rel.plt : { *(.rel.plt) } } INSERT AFTER .rel.dyn;
