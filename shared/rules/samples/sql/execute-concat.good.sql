CREATE FUNCTION count_open(tab text, owner_name text, max_rows integer) RETURNS bigint LANGUAGE plpgsql AS $$
DECLARE n bigint; label text;
BEGIN
  -- EXECUTE 'SELECT ' || tab is the fault this file must not show.
  EXECUTE format('SELECT count(*) FROM %I WHERE owner = $1', tab) INTO n USING owner_name;
  EXECUTE format('SELECT count(*) FROM %I', 'open_' || tab) INTO n;
  EXECUTE 'SELECT count(*) FROM ' || quote_ident('open_' || tab) || ' WHERE owner = $1' INTO n USING owner_name || '%';
  EXECUTE 'SELECT count(*) FROM ' || tab::regclass || ' LIMIT ' || max_rows::int INTO n;
  EXECUTE 'SELECT ' || quote_literal(owner_name) INTO label;
  EXECUTE 'SELECT ' || coalesce(quote_literal(owner_name), 'NULL') INTO label;
  EXECUTE 'SELECT 1 ORDER BY 1 ' || CASE WHEN max_rows > 0 THEN 'ASC' ELSE 'DESC' END INTO n;
  EXECUTE 'SET LOCAL ' || 'work_mem = 4096';
  EXECUTE $q$ SELECT t.a || t.b FROM (SELECT 'x' AS a, 'y' AS b) AS t $q$ INTO label;
  FOR label IN EXECUTE 'SELECT 1::text' LOOP n := (n::text || label)::bigint; END LOOP;
  label := 'EXECUTE ' || tab;
  RETURN n;
END;
$$;

GRANT EXECUTE ON FUNCTION count_open(text, text, integer) TO CURRENT_USER;
SELECT 'execute: ' || current_user;
