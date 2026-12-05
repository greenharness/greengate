- **`audit-python` splits a requirements file that has `-r`/`-c` includes
  (f50).** A direct reference beside an include, or inside an included
  file, no longer holds the whole directory: the references are held,
  named by file and line, and the rest is audited. An `-r` file is read in
  place, a `-c` file is named by absolute path; a `-c` file that holds a
  reference, or an include that is a URL or cannot be read, keeps the
  whole-directory hold.
