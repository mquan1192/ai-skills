using System;

namespace Sample.Fixture
{
    [Serializable]
    public class Engine : IDisposable
    {
        public int Count { get; set; } = 5;
        private readonly string _name = "FIXTURE-STRING-DO-NOT-LEAK";

        public Engine(string name) : base()
        {
            _name = name;
        }

        public T Get<T>(int index) where T : class
        {
            return null;
        }

        public string Name => _name;

        public int Twice(int x) => x * 2;

        public void Dispose()
        {
            var s = @"verbatim { brace";
        }

        public delegate void Handler(int code);
    }

    internal interface IRunner
    {
        void Run(int times);
    }
}
