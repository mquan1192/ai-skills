#ifndef UTIL_H
#define UTIL_H

struct Point
{
    int x;
    int y;
};

typedef struct
{
    int w;
} Size;

enum class Color : int
{
    Red,
    Green
};

int add(int a, int b);
static QMutex g_mutex(QMutex::Recursive);
using Callback = void (*)(int);

#endif
