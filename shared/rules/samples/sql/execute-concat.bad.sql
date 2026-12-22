CREATE FUNCTION count_open(tab text, owner_name text) RETURNS bigint LANGUAGE plpgsql AS $$
DECLARE n bigint;
BEGIN
  EXECUTE 'SELECT count(*) FROM ticket WHERE owner = ''' || owner_name || '''' INTO n; -- flagged
  EXECUTE 'SELECT count(*) FROM ' || quote_ident(tab) || ' WHERE owner = ' || owner_name INTO n; -- flagged
  execute -- flagged
    'SELECT count(*) FROM '
    || tab
    INTO n;
  EXECUTE ('DROP VIEW IF EXISTS ' || tab); -- flagged
  RETURN n;
END;
$$;
