#include "widget.h"

namespace ui {

Widget::Widget(QWidget *parent)
    : QWidget{parent},
      m_count{0}
{
    // a comment with { unbalanced brace
    const char *s = "text with } brace";
    char c = '{';
}

Widget::~Widget() = default;

int Widget::count() const
{
    return m_count;
}

#if 0
void Widget::deadCode()
{
}
#endif

#ifdef Q_OS_WIN
void Widget::setTitle(const QString &title)
{
#else
void Widget::setTitle(const QString &title)
{
#endif
    setWindowTitle(title);
}

Widget *Widget::create(int kind,
                       bool visible)
{
    auto f = [](int x) { return x + 1; };
    return nullptr;
}

bool Widget::operator==(const Widget &other) const
{
    return m_count == other.m_count;
}

} // namespace ui
// helper: doc comment right above the function
static int helper(int a)
{
    if (a > 0) {
        return a;
    }
    return 0;
}

template <typename T>
T maxOf(T a, T b)
{
    return a > b ? a : b;
}
