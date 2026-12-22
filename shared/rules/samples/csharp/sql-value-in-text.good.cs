using System;
using System.Data.Common;

namespace SqlValueInTextGood
{
    public static class OrderSearch
    {
        private const string Table = "orders";

        public static void Fill(DbCommand command, string name, int page)
        {
            command.CommandText = "SELECT id FROM orders WHERE customer = @name";
            command.CommandText = $"SELECT id FROM {Table} WHERE customer = @name"; // the name of a table, from the code
            command.CommandText = "SELECT id FROM " + Table + " WHERE customer = @name";
            command.CommandText = $"SELECT id FROM orders WHERE {Table}.customer = @{nameof(name)}";
            // "SELECT id FROM orders WHERE customer = '" + name + "'" is the fault, here only a comment
            string sql = "SELECT id FROM orders " +
                "WHERE customer = " + "@name";
            Console.WriteLine($"Select page = {page} from the list, {sql.Length}");
            Console.WriteLine("Update of order = " + page);
        }

        // The library turns each hole into a parameter.
        public static object Find(ISet set, string name) =>
            set.FromSqlInterpolated($"SELECT id FROM orders WHERE customer = {name}");
    }

    public interface ISet { object FromSqlInterpolated(FormattableString sql); }
}
