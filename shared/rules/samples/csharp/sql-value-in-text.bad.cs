using System.Data.Common;

namespace SqlValueInTextBad
{
    public interface Store { System.Threading.Tasks.Task<int> ExecuteSqlRawAsync(string sql); }

    public static class OrderSearch
    {
        public static void Fill(DbCommand command, string name, string status, int id)
        {
            command.CommandText = $"SELECT id FROM orders WHERE customer = '{name}'"; // flagged
            command.CommandText = "SELECT id FROM orders WHERE customer = '" + name + "'"; // flagged
            command.CommandText = $"select id from orders where customer like '%{name}%'"; // flagged
            command.CommandText = $"UPDATE orders SET status = '{status}' WHERE id = @id"; // flagged
            command.CommandText = "DELETE FROM orders WHERE id = " + id; // flagged
            command.CommandText = $"INSERT INTO orders (id, status) VALUES (@id, '{status}')"; // flagged
            command.CommandText += $" AND status IN ({status})"; // flagged
            command.CommandText = $@"SELECT id FROM orders WHERE status = {status}"; // flagged
            command.CommandText = $"""SELECT id FROM orders WHERE status = '{status}'"""; // flagged
        }

        public static void Remove(Store db, string name)
        {
            db.ExecuteSqlRawAsync($"DELETE FROM orders WHERE customer = '{name}'"); // flagged
        }
    }
}
