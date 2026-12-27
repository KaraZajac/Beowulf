// Where Beowulf stands. The one place to change when it has been on a real radio; every sentence about it on the site hangs on this.
//
// The day of the first real radio, as "2027-01-15", or null as long as there was none.
export const FIRST_RADIO = null;
// true once install/build.py says READY: then the installer writes to real radios.
export const INSTALLS = false;
// Search engines may come once the site is public.
export const PUBLIC = false;

export const real = FIRST_RADIO !== null;
