#pragma once
#include <QWidget>
#include <functional>

#define WIDGET_VERSION 3
#define MAKE_ID(a, b) ((a) << 8 | (b))

namespace ui {

class EXPORT_API Widget : public QWidget
{
    Q_OBJECT
public:
    explicit Widget(QWidget *parent = nullptr);
    ~Widget() override;
    int count() const;
    void setTitle(const QString &title = "FIXTURE-STRING-DO-NOT-LEAK");
    static Widget *create(int kind,
                          bool visible);
    bool operator==(const Widget &other) const;
    enum Mode { ModeA, ModeB };

signals:
    void changed(int value);

public slots:
    void onClicked() { m_count++; }

private:
    int m_count = 0;
    std::function<void(int)> m_cb;
    QTimer m_timer{this};
};

} // namespace ui
