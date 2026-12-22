CREATE TABLE audit_line (id integer PRIMARY KEY, note text NOT NULL);

CREATE FUNCTION add_line(line_id integer, line_note text) RETURNS void LANGUAGE plpgsql AS $$
BEGIN
  INSERT INTO audit_line VALUES (line_id, line_note);
EXCEPTION
  WHEN OTHERS THEN NULL; -- flagged
END;
$$;

DO $$
BEGIN
  PERFORM add_line(1, 'first');
EXCEPTION
  when unique_violation then raise notice 'repeated';
  when others then -- flagged
    -- nothing to do
END;
$$;
