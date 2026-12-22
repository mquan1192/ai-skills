CREATE TABLE staff (login text PRIMARY KEY, is_admin boolean NOT NULL);

CREATE FUNCTION is_admin(who text) RETURNS boolean -- flagged
LANGUAGE sql STABLE SECURITY DEFINER AS $$
  SELECT s.is_admin FROM staff s WHERE s.login = who;
$$;

create or replace function add_staff(who text) returns void as $body$ -- flagged
begin
  -- A SET search_path that stands inside the body comes too late.
  perform set_config('search_path', 'app', true);
  insert into staff (login, is_admin) values (who, false);
end;
$body$ language plpgsql security definer;

CREATE PROCEDURE clear_staff() LANGUAGE sql SECURITY DEFINER -- flagged
AS 'DELETE FROM staff WHERE NOT is_admin';

-- Without pg_temp at the end of the path, a temporary table named staff is found first.
CREATE FUNCTION count_admins() RETURNS bigint -- flagged
LANGUAGE sql STABLE SECURITY DEFINER SET search_path = public AS $$
  SELECT count(*) FROM staff WHERE is_admin;
$$;
