CREATE TYPE image AS (name text, width int, height int);
CREATE TYPE meta  AS (title text, authors text[], tags text[], images image[]);
