CREATE TABLE parcel (
  id bigint PRIMARY KEY,
  created_at timestamptz NOT NULL DEFAULT now(),
  updated_at timestamp with time zone DEFAULT current_timestamp NOT NULL, -- not timezone('utc', now())
  due_at timestamptz,
  local_day date NOT NULL DEFAULT (now() AT TIME ZONE 'Asia/Tokyo')::date,
  utc_wall_time timestamp without time zone DEFAULT timezone('utc', now()),
  zone text NOT NULL DEFAULT 'timestamptz DEFAULT timezone(utc, now())'
);

SELECT timezone('Asia/Ho_Chi_Minh', created_at) FROM parcel;
