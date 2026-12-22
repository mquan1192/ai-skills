CREATE TABLE audit_line (id integer PRIMARY KEY, note text NOT NULL);

CREATE FUNCTION add_line(line_id integer, line_note text) RETURNS text LANGUAGE plpgsql AS $$
BEGIN
  INSERT INTO audit_line VALUES (line_id, line_note);
  RETURN 'added';
EXCEPTION
  -- WHEN OTHERS THEN NULL; END would hide every other failure.
  WHEN unique_violation THEN RETURN 'exists';
  WHEN OTHERS THEN
    RAISE LOG 'add_line % failed: %', line_id, SQLERRM;
    RAISE;
END;
$$;

DO $$
BEGIN
  DROP TABLE no_such_table;
EXCEPTION
  WHEN undefined_table THEN NULL;
END;
$$;

SELECT 'WHEN OTHERS THEN NULL; END' AS note, CASE WHEN true THEN NULL END AS empty_value;
