import type { en } from './en';

export const vi: typeof en = {
  update: {
    title: 'Đã đến lúc cập nhật',
    body: 'Phiên bản Boilerplate này không còn được hỗ trợ. Hãy cập nhật lên phiên bản mới nhất để tiếp tục quẹt và trò chuyện.',
    action: 'Cập nhật',
  },
  softUpdate: { title: 'Đã có phiên bản mới', action: 'Nhấn để cập nhật', dismiss: 'Đóng' },
  maintenance: {
    title: 'Chúng tôi sẽ quay lại ngay',
    body: 'Boilerplate đang được bảo trì. Chúng tôi đang xử lý và sẽ sớm hoạt động trở lại.',
    until: 'Dự kiến hoạt động lại lúc {{time}}',
  },
};
