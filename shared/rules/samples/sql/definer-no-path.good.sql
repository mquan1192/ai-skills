CREATE TABLE staff (login text PRIMARY KEY, is_admin boolean NOT NULL);

-- A SECURITY DEFINER function without a path is the fault; this one sets it.
CREATE FUNCTION is_admin(who text) RETURNS boolean
LANGUAGE sql STABLE SECURITY DEFINER SET search_path = pg_catalog, app, pg_temp AS $$
  SELECT true WHERE who = 'root';
$$;

create or replace function add_staff(who text) returns void as $body$
begin
  insert into app.staff (login, is_admin) values (who, false);
end;
$body$ language plpgsql security definer set search_path = '';

CREATE FUNCTION staff_count() RETURNS bigint LANGUAGE sql STABLE AS $$
  SELECT count(*) FROM staff WHERE login <> 'SECURITY DEFINER';
$$;

CREATE FUNCTION plain_invoker() RETURNS text LANGUAGE sql SECURITY INVOKER
AS 'SELECT current_user::text';

COMMENT ON FUNCTION plain_invoker() IS 'CREATE FUNCTION x() LANGUAGE sql SECURITY DEFINER';

-- C code resolves its names itself.
CREATE FUNCTION raw_copy(text) RETURNS text AS 'textin' LANGUAGE internal STRICT SECURITY DEFINER;

CREATE FUNCTION count_admins() RETURNS bigint
LANGUAGE sql STABLE SECURITY DEFINER SET search_path TO 'public', 'pg_temp' AS $$
  SELECT count(*) FROM staff WHERE is_admin;
$$;
